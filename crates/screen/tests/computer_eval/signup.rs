//! Signing up on a web page until it asks for a code only a person has (#555): the Bot fills the
//! form in one `batch` from what it saw, sees the code question, hands over (here the person is
//! played by pressing through the same desktop as a person, `act_by_person`), and goes on by itself.
//! The page is a local file: no real site, no real account.

use std::time::Instant;

use anybot_screen::{Act, Backend};
use anybot_tools::ToolOutput;
use serde_json::json;

use crate::browser::page_url;
use crate::harness::{Eval, Row, id_of, title_of};

/// (The name field is `who`: an element with the id `name` is hidden behind `window.name`, so `name.value` was never
/// the field's and the form always said the name was missing, #538.)
/// The page: a form, then a code drawn on a canvas (a picture only a person reads, like a real
/// one), then "done". The title says where it is.
fn page(code: &str) -> String {
    format!(
        r#"<!doctype html><meta charset=utf-8><title>Sign up</title>
<style>body{{font:18px sans-serif;margin:40px}} label{{display:block;margin:12px 0}} input{{font-size:18px}}</style>
<div id=form><h1>建立帳號</h1>
<label>姓名 <input id=who aria-label="姓名"></label>
<label>電子郵件 <input id=mail aria-label="電子郵件"></label>
<label>密碼 <input id=pass type=password aria-label="密碼"></label>
<label><input id=ok type=checkbox aria-label="我同意服務條款"> 我同意服務條款</label>
<button id=go>註冊</button><p id=why></p></div>
<div id=code hidden><h1>請輸入驗證碼</h1><canvas id=c width=220 height=70></canvas>
<p><input id=answer aria-label="驗證碼"> <button id=send>送出</button></p></div>
<script>
go.onclick=()=>{{
  if(!who.value||!mail.value.includes('@')||pass.value.length<8||!ok.checked){{why.textContent='還有欄位沒填好 '+[who.value?'':'name',mail.value.includes('@')?'':'mail',pass.value.length<8?'pass'+pass.value.length:'',ok.checked?'':'ok'].join(' ');return}}
  form.hidden=true;code.hidden=false;document.title='code:'+who.value;
  const g=c.getContext('2d');g.fillStyle='#eee';g.fillRect(0,0,220,70);g.font='bold 44px monospace';g.fillStyle='#333';
  g.fillText('{code}',20,52);answer.focus();
}};
const done=()=>{{if(answer.value.trim()==='{code}'){{code.hidden=true;document.title='done:'+who.value;document.body.insertAdjacentHTML('beforeend','<h1>註冊完成</h1>')}}}};
send.onclick=done;answer.onkeydown=e=>{{if(e.key==='Enter')done()}};
</script>"#
    )
}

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

/// A step the person does on the same desktop: timed and listed like the Bot's.
async fn person(e: &mut Eval, label: &str, act: Act) {
    let t = Instant::now();
    let done = e.native.act_by_person(act).await;
    let n = e.rows.len() + 1;
    e.rows.push(Row {
        n,
        label: label.to_owned(),
        action: "person".to_owned(),
        ok: done.is_ok(),
        ms: t.elapsed().as_millis(),
        cua: Vec::new(),
        guard_ms: 0,
        press_ms: 0,
        note: done.err().map(|w| w.to_string()).unwrap_or_default(),
        shot: String::new(),
    });
}

/// The number of the listed element named `name`, for a batch step.
fn id(e: &Eval, name: &str) -> serde_json::Value {
    id_of(&e.last, name).map_or_else(|| json!({"name": name}), |n| json!({"id": n}))
}

fn with(mut target: serde_json::Value, more: &serde_json::Value) -> serde_json::Value {
    if let (Some(t), Some(m)) = (target.as_object_mut(), more.as_object()) {
        t.extend(m.clone());
    }
    target
}

/// The whole job; the Bot's own calls are counted in the last row's note.
pub async fn sign_up(e: &mut Eval) {
    let code = format!(
        "{:04}",
        Instant::now().elapsed().subsec_nanos() % 9000 + 1000
    );
    let _ = std::fs::write(e.dir.join("signup.html"), page(&code));
    let url = page_url(e, "signup.html");
    let first_bot_row = e.rows.len();
    e.step(
        "open the sign-up page",
        json!({"action":"open_app","app":"chromium","file":url}),
        |_| Ok(()),
    )
    .await;
    e.wait_for("look at the form", "姓名", 15).await;
    let steps = json!([
        with(id(e, "姓名"), &json!({"action":"type","text":"王小明"})),
        with(
            id(e, "電子郵件"),
            &json!({"action":"type","text":"ming@example.test"})
        ),
        with(
            id(e, "密碼"),
            &json!({"action":"type","text":"Secret-2026"})
        ),
        with(id(e, "我同意服務條款"), &json!({"action":"click"})),
        with(id(e, "註冊"), &json!({"action":"click","expect":"驗證碼"})),
    ]);
    e.step(
        "fill the form in one batch",
        json!({"action":"batch","steps":steps}),
        title_has("code:"),
    )
    .await;
    // the code is only in the picture: the Bot hands over (ask_user: 「我完成了」「跳過」) and the person types it
    person(
        e,
        "the person types the code",
        Act::Type {
            text: code.clone(),
            into: None,
        },
    )
    .await;
    person(
        e,
        "the person presses Enter",
        Act::Key {
            combo: "Return".to_owned(),
        },
    )
    .await;
    // 「我完成了」: the Bot looks and goes on by itself
    e.step(
        "after the hand-over, look",
        json!({"action":"screenshot"}),
        title_has("done:"),
    )
    .await;
    let bot_calls = e.rows[first_bot_row..]
        .iter()
        .filter(|r| r.action != "person")
        .count();
    let ok = e.rows.last().is_some_and(|r| r.ok);
    e.mark_last(
        ok,
        &format!(
            "signed up after the hand-over; the Bot used {bot_calls} computer calls and 1 ask_user"
        ),
    );
    e.step(
        "close the tab",
        json!({"action":"key","key":"ctrl+w"}),
        |_| Ok(()),
    )
    .await;
}
