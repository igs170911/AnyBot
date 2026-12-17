//! The person's own browser (#563): the person is already signed in to a shop in their everyday Chromium (here a
//! profile of the evaluation's own, never the person's real one); the Bot opens that same browser with the screen
//! tool like a person, sees it is signed in, puts a thing in the cart and checks out in one `batch`, and hands the
//! payment to the person, going on by itself once it is paid. The browser is started plainly: no debugging port,
//! no automation switch. The shop is a local file: no real site, no real account.

use std::time::Instant;

use anybot_screen::{Act, Backend};
use anybot_tools::ToolOutput;
use serde_json::json;

use crate::browser::page_url;
use crate::harness::{Eval, Row, id_of, title_of};

/// The shop: a sign-in form until someone signed in (kept by the browser), then a product, the cart, and a payment
/// only a person confirms. The title says where it is.
pub const SHOP: &str = r#"<!doctype html><meta charset=utf-8><title>Shop</title>
<style>body{font:18px sans-serif;margin:40px} label{display:block;margin:12px 0} input,button{font-size:18px}</style>
<div id=login hidden><h1>登入商店</h1>
<label>帳號 <input id=user aria-label="帳號" autofocus></label>
<label>密碼 <input id=pw type=password aria-label="密碼"></label>
<button id=enter>登入</button></div>
<div id=store hidden><h1 id=hi></h1><p>保溫杯 NT$450</p><button id=add>加入購物車</button>
<p id=cart>購物車是空的</p><button id=checkout>結帳</button></div>
<div id=pay hidden><h1>確認付款</h1><p>保溫杯 NT$450</p><button id=confirm>確認付款</button></div>
<script>
const show=w=>{for(const d of [login,store,pay])d.hidden=d.id!==w};
const signedIn=()=>{const u=localStorage.getItem('user');if(!u){show('login');document.title='Shop: sign in';return}
  hi.textContent='歡迎 '+u;show('store');document.title='Shop: '+u};
enter.onclick=()=>{if(user.value&&pw.value){localStorage.setItem('user',user.value);signedIn()}};
pw.onkeydown=e=>{if(e.key==='Enter')enter.onclick()};
add.onclick=()=>{cart.textContent='購物車：保溫杯 1 個'};
checkout.onclick=()=>{if(cart.textContent.includes('1 個')){show('pay');document.title='Shop: pay';confirm.focus()}};
confirm.onclick=()=>{pay.hidden=true;document.title='Shop: paid';document.body.insertAdjacentHTML('beforeend','<h1>付款完成</h1>')};
// the person confirms with Enter wherever the focus is
document.addEventListener('keydown',e=>{if(!pay.hidden&&e.key==='Enter')confirm.onclick()});
signedIn();
</script>"#;

fn title_has(want: &'static str) -> impl Fn(&ToolOutput) -> Result<(), String> {
    move |o| {
        let t = title_of(&o.text);
        if t.contains(want) {
            Ok(())
        } else {
            Err(format!("window title is \"{t}\", wanted \"{want}\""))
        }
    }
}

fn id(e: &Eval, name: &str) -> serde_json::Value {
    id_of(&e.last, name).map_or_else(|| json!({"name": name}), |n| json!({"id": n}))
}

fn with(mut target: serde_json::Value, more: &serde_json::Value) -> serde_json::Value {
    if let (Some(t), Some(m)) = (target.as_object_mut(), more.as_object()) {
        t.extend(m.clone());
    }
    target
}

fn person_row(e: &mut Eval, label: &str, ms: u128, ok: bool) {
    let n = e.rows.len() + 1;
    e.rows.push(Row {
        n,
        label: label.to_owned(),
        action: "person".to_owned(),
        ok,
        ms,
        cua: Vec::new(),
        guard_ms: 0,
        press_ms: 0,
        phases: Vec::new(),
        reads: 0,
        note: String::new(),
        shot: String::new(),
    });
}

/// The switches of every browser main process on the desktop now, from `/proc` (only what the browser itself says it
/// was started with). The page opens in the browser that already runs (one process per profile), and not every
/// desktop can say which process owns the front window, so all of them are looked at: none may be automated.
/// (Chrome rewrites its own command line into one string with spaces, so both are split on.)
fn browser_switches() -> Vec<String> {
    let Ok(procs) = std::fs::read_dir("/proc") else {
        return Vec::new();
    };
    let mut switches = Vec::new();
    for entry in procs.flatten() {
        let Ok(cmd) = std::fs::read(entry.path().join("cmdline")) else {
            continue;
        };
        let args: Vec<String> = cmd
            .split(|b| *b == 0 || *b == b' ')
            .map(|a| String::from_utf8_lossy(a).into_owned())
            .filter(|a| !a.is_empty())
            .collect();
        let is_browser = args
            .first()
            .is_some_and(|p| p.ends_with("chrome") || p.ends_with("chromium"));
        if is_browser && !args.iter().any(|a| a.starts_with("--type=")) {
            switches.extend(args.into_iter().filter(|a| a.starts_with("--")));
        }
    }
    switches
}

/// Before the Bot: the person signs in to the shop in their own browser, once, the way they always would.
pub async fn person_signs_in(e: &mut Eval, url: &str) {
    e.step(
        "(the person) open the shop in their browser",
        json!({"action":"open_app","app":"chromium","file":url}),
        |_| Ok(()),
    )
    .await;
    e.wait_for("(the person) the sign-in form", "帳號", 15)
        .await;
    let t = Instant::now();
    let mut ok = true;
    // a person clicks the field before typing: the page's own autofocus is not always where the keyboard is
    ok &= click_named(e, "帳號").await;
    ok &= e
        .native
        .act_by_person(Act::Type {
            text: "daniel".to_owned(),
            into: None,
            replace: false,
        })
        .await
        .is_ok();
    ok &= click_named(e, "密碼").await;
    for act in [
        Act::Type {
            text: "secret-pw".to_owned(),
            into: None,
            replace: false,
        },
        Act::Key {
            combo: "Return".to_owned(),
        },
    ] {
        ok &= e.native.act_by_person(act).await.is_ok();
    }
    ok &= enter_or_click(e).await;
    person_row(e, "(the person) signs in", t.elapsed().as_millis(), ok);
    e.wait_for("(the person) signed in", "歡迎 daniel", 10)
        .await;
    e.step(
        "(the person) close the tab",
        json!({"action":"key","key":"ctrl+w"}),
        |_| Ok(()),
    )
    .await;
}

/// The person clicks the element called `name` on the screen now.
async fn click_named(e: &Eval, name: &str) -> bool {
    let Ok(shot) = e.native.shot().await else {
        return false;
    };
    let Some(el) = shot.elements.iter().find(|el| el.name == name) else {
        return false;
    };
    let click = Act::Click {
        at: el.rect.center(),
        element: None,
        right: false,
        double: false,
        mods: Vec::new(),
    };
    e.native.act_by_person(click).await.is_ok()
}

/// Whether the screen shows `text` now (a quiet look: no row in the report).
async fn shows(e: &Eval, text: &str) -> bool {
    e.native
        .shot()
        .await
        .is_ok_and(|s| s.elements.iter().any(|el| el.name.contains(text)))
}

/// The person's Enter is sometimes lost on the way to the page: on a busy machine the desktop's input method (fcitx5
/// holds the keyboard here) let every letter through and dropped the Return (1205-21 runs: the page saw
/// `… p@pw w@pw` and no Enter). A person who sees nothing happen clicks 登入, so this one does too.
async fn enter_or_click(e: &Eval) -> bool {
    for _ in 0..10 {
        if shows(e, "歡迎 daniel").await {
            return true;
        }
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    }
    let Ok(shot) = e.native.shot().await else {
        return false;
    };
    let Some(button) = shot.elements.iter().find(|el| el.name == "登入") else {
        return false;
    };
    let click = Act::Click {
        at: button.rect.center(),
        element: None,
        right: false,
        double: false,
        mods: Vec::new(),
    };
    e.native.act_by_person(click).await.is_ok()
}

/// The Bot's job: from "buy it" to paid, with the person only for the payment.
async fn bot_buys(e: &mut Eval, url: &str) -> usize {
    let first = e.rows.len();
    e.step(
        "open the person's browser on the shop",
        json!({"action":"open_app","app":"chromium","file":url}),
        |_| Ok(()),
    )
    .await;
    e.wait_for("look: already signed in", "歡迎 daniel", 15)
        .await;
    let steps = json!([
        with(
            id(e, "加入購物車"),
            &json!({"action":"click","expect":"1 個"})
        ),
        with(
            id(e, "結帳"),
            &json!({"action":"click","expect":"確認付款"})
        ),
    ]);
    e.step(
        "add to the cart and check out in one batch",
        json!({"action":"batch","steps":steps}),
        title_has("Shop: pay"),
    )
    .await;
    let native = e.native.clone();
    let person = tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        let t = Instant::now();
        let done = native
            .act_by_person(Act::Key {
                combo: "Return".to_owned(),
            })
            .await;
        (t.elapsed().as_millis(), done.is_ok())
    });
    let hand = json!({"hand_over": true, "action": "hand_over",
        "instruction": "請確認付款 NT$450", "done_when": "付款完成"});
    e.step("hand the payment over; goes on by itself", hand, |o| {
        if o.text.contains("出現了「付款完成」") {
            Ok(())
        } else {
            Err(format!("did not go on by itself: {}", o.text))
        }
    })
    .await;
    let (ms, ok) = person.await.unwrap_or((0, false));
    person_row(
        e,
        "the person confirmed the payment (during the step above)",
        ms,
        ok,
    );
    e.rows[first..]
        .iter()
        .filter(|r| r.action != "person")
        .count()
}

/// The whole job.
pub async fn buy_signed_in(e: &mut Eval) {
    let _ = std::fs::write(e.dir.join("shop.html"), SHOP);
    let url = page_url(e, "shop.html");
    person_signs_in(e, &url).await;
    let calls = bot_buys(e, &url).await;
    let switches = browser_switches();
    let automated: Vec<&String> = switches
        .iter()
        .filter(|s| {
            [
                "--remote-debugging",
                "--enable-automation",
                "--headless",
                "--user-data-dir",
            ]
            .iter()
            .any(|bad| s.starts_with(bad))
        })
        .collect();
    let ok =
        e.rows.iter().rev().take(2).all(|r| r.ok) && automated.is_empty() && !switches.is_empty();
    e.mark_last(
        ok,
        &format!(
            "paid after the hand-over; the Bot used {calls} calls; the browser's own switches: {} (automation ones: {automated:?})",
            switches.len()
        ),
    );
    e.step(
        "close the tab",
        json!({"action":"key","key":"ctrl+w"}),
        |_| Ok(()),
    )
    .await;
}
