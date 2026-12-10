//! Pointing without clicking on a real page: resting the pointer on a button and holding one down.

use std::time::Duration;

use anybot_tools::ToolOutput;
use serde_json::json;

use crate::browser::page_url;
use crate::harness::{Eval, title_of};

const PAGE: &str = r#"<!doctype html><meta charset=utf-8><title>Hold Page</title>
<p><button id=h style="font-size:30px" onmouseenter="document.title='hovered'">Hover me</button></p>
<p><button id=p style="font-size:30px">Hold me</button></p>
<script>
let down=0;
p.onmousedown=()=>{down=Date.now()};
p.onmouseup=()=>{document.title='held:'+(Date.now()-down)};
</script>"#;

fn any(_: &ToolOutput) -> Result<(), String> {
    Ok(())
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

/// The page says how long the button was down: at least most of what was asked.
fn held_at_least(ms: u64) -> impl Fn(&ToolOutput) -> Result<(), String> {
    move |o| {
        let t = title_of(&o.text);
        let got = t.split("held:").nth(1).and_then(|r| {
            r.chars()
                .take_while(char::is_ascii_digit)
                .collect::<String>()
                .parse::<u64>()
                .ok()
        });
        match got {
            Some(n) if n >= ms => Ok(()),
            _ => Err(format!(
                "window title is \"{t}\", wanted held for {ms}ms or more"
            )),
        }
    }
}

/// Open the page, hover the first button, hold the second for 800ms, then close the tab.
pub async fn hover_and_hold(e: &mut Eval) {
    let _ = std::fs::write(e.dir.join("hold.html"), PAGE);
    let url = page_url(e, "hold.html");
    let args = json!({"action":"open_app","app":"chromium","file":url});
    e.step("open browser on the hold page", args, any).await;
    tokio::time::sleep(Duration::from_millis(2500)).await;
    let look = json!({"action":"screenshot"});
    e.step("look at the page", look.clone(), title_has("Hold Page"))
        .await;
    let hover = json!({"action":"hover","name":"Hover me"});
    e.step("hover the first button", hover, any).await;
    e.step(
        "the page saw the pointer come in",
        look.clone(),
        title_has("hovered"),
    )
    .await;
    let hold = json!({"action":"long_press","name":"Hold me","ms":800});
    e.step("hold the second button 800ms", hold, any).await;
    e.step("the page saw it held", look, held_at_least(700))
        .await;
    e.step("close the tab", json!({"action":"key","key":"ctrl+w"}), any)
        .await;
}
