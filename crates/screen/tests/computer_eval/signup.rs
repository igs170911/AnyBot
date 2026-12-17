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

/// (The name field is `fullname`: an element with the id `name` is hidden behind `window.name`, so `name.value` was
/// never the field's and the form always said the name was missing, #538.)
/// The page: a form, then a code drawn on a canvas (a picture only a person reads, like a real
/// one), then "done". The title says where it is.
pub fn page(code: &str) -> String {
    format!(
        r#"<!doctype html><meta charset=utf-8><title>Sign up</title>
<style>body{{font:18px sans-serif;margin:40px}} label{{display:block;margin:12px 0}} input{{font-size:18px}}</style>
<div id=form><h1>建立帳號</h1>
<label>姓名 <input id=fullname aria-label="姓名"></label>
<label>電子郵件 <input id=mail aria-label="電子郵件"></label>
<label>密碼 <input id=pass type=password aria-label="密碼"></label>
<label><input id=ok type=checkbox aria-label="我同意服務條款"> 我同意服務條款</label>
<button id=go>註冊</button><p id=why></p></div>
<div id=code hidden><h1>請輸入驗證碼</h1><canvas id=c width=220 height=70></canvas>
<p><input id=answer aria-label="驗證碼"> <button id=send>送出</button></p></div>
<script>
go.onclick=()=>{{
  if(!fullname.value||!mail.value.includes('@')||pass.value.length<8||!ok.checked){{why.textContent='還有欄位沒填好 '+[fullname.value?'':'name',mail.value.includes('@')?'':'mail',pass.value.length<8?'pass'+pass.value.length:'',ok.checked?'':'ok'].join(' ');return}}
  form.hidden=true;code.hidden=false;document.title='code:'+fullname.value;
  const g=c.getContext('2d');g.fillStyle='#eee';g.fillRect(0,0,220,70);g.font='bold 44px monospace';g.fillStyle='#333';
  g.fillText('{code}',20,52);answer.focus();
}};
const done=()=>{{if(answer.value.trim()==='{code}'){{code.hidden=true;document.title='done:'+fullname.value;document.body.insertAdjacentHTML('beforeend','<h1>註冊完成</h1>')}}}};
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

/// The form in one batch, from the one look before it.
async fn fill_form(e: &mut Eval) {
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
}

/// The code goes to the person; the Bot goes on when the page says it is done.
async fn hand_code_over(e: &mut Eval, code: &str) {
    // the code is only in the picture: the Bot hands it over (one card); the person types it on the same desktop
    // a moment later, and the card closes by itself when the page says it is done (#562)
    let native = e.native.clone();
    let typed = code.to_owned();
    let person = tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        let t = Instant::now();
        let a = native
            .act_by_person(Act::Type {
                text: typed,
                into: None,
                replace: false,
            })
            .await;
        let b = native
            .act_by_person(Act::Key {
                combo: "Return".to_owned(),
            })
            .await;
        (t.elapsed().as_millis(), a.is_ok() && b.is_ok())
    });
    let hand = json!({"hand_over": true, "action": "hand_over",
        "instruction": "請輸入圖上的驗證碼", "done_when": "註冊完成"});
    e.step("hand the code over; goes on by itself", hand, |o| {
        if o.text.contains("出現了「註冊完成」") {
            Ok(())
        } else {
            Err(format!("did not go on by itself: {}", o.text))
        }
    })
    .await;
    let (ms, ok) = person.await.unwrap_or((0, false));
    let n = e.rows.len() + 1;
    e.rows.push(Row {
        n,
        label: "the person typed the code and pressed Enter (during the step above)".to_owned(),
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

/// The whole job; the Bot's own calls are counted in the last row's note.
pub async fn sign_up(e: &mut Eval) {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.subsec_nanos());
    let code = format!("{:04}", nanos % 9000 + 1000);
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
    fill_form(e).await;
    hand_code_over(e, &code).await;
    let bot_calls = e.rows[first_bot_row..]
        .iter()
        .filter(|r| r.action != "person")
        .count();
    let ok = e.rows.iter().rev().take(2).all(|r| r.ok);
    e.mark_last(
        ok,
        &format!(
            "signed up after the hand-over; the Bot used {bot_calls} calls (the hand-over among them)"
        ),
    );
    e.step(
        "close the tab",
        json!({"action":"key","key":"ctrl+w"}),
        |_| Ok(()),
    )
    .await;
}
