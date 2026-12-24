//! What a person expects of the screen without thinking (12-24): a page that answers late, a shortcut written with a
//! capital, two lines in one field, a ticked box, a button far down the page, going back to a program open already.

use anybot_tools::ToolOutput;
use serde_json::json;

use crate::browser::page_url;
use crate::harness::{Eval, title_of};

const PAGE: &str = r#"<!doctype html><meta charset=utf-8><title>Everyday Page</title>
<button onclick="setTimeout(()=>{out.textContent='payment done';},1500)">Pay slowly</button>
<label><input type=checkbox>Agree</label>
<p id=out>nothing yet</p>
<textarea id=t aria-label="Message"></textarea>
<div style="height:2500px"></div><button onclick="document.title='far pressed'">Far away</button>
<script>onkeydown=e=>{if(e.key.toLowerCase()=='s'&&e.ctrlKey){document.title='save'+(e.shiftKey?' as':' only');e.preventDefault()}}</script>"#;

fn says(want: &'static str) -> impl Fn(&ToolOutput) -> Result<(), String> {
    move |o| {
        if !o.is_error && o.text.contains(want) {
            Ok(())
        } else {
            Err(format!("the answer does not say \"{want}\""))
        }
    }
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

/// The page, and back to it from another page of the same browser by its title.
pub async fn as_a_person_expects(e: &mut Eval) {
    let _ = std::fs::write(e.dir.join("everyday.html"), PAGE);
    let url = page_url(e, "everyday.html");
    let open = json!({"action":"open_app","app":"chromium","file":url});
    e.step("open the page", open, |_| Ok(())).await;
    e.wait_for("wait for the page", "Pay slowly", 15).await;
    let pay = json!({"action":"batch","steps":[
        {"action":"click","name":"Pay slowly","expect":"payment done"},
        {"action":"click","name":"Agree"}
    ]});
    e.step("a late answer is waited for", pay, says("Agree [selected]"))
        .await;
    let save = json!({"action":"key","key":"ctrl+S"});
    e.step("ctrl+S is ctrl and s", save, title_has("save only"))
        .await;
    let lines = json!({"action":"type","name":"Message","text":"line one\nline two 中文"});
    e.step("two lines in one field", lines, says("line two 中文"))
        .await;
    let far = json!({"action":"click","name":"Far away"});
    e.step("a button far down the page", far, title_has("far pressed"))
        .await;
    let back = json!({"action":"open_app","app":"chromium"});
    e.step(
        "the browser is open already",
        back,
        title_has("far pressed"),
    )
    .await;
    let close = json!({"action":"key","key":"ctrl+w"});
    e.step("close the tab", close, |_| Ok(())).await;
}
