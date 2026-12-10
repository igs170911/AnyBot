//! A saved login typed into a real browser by the screen tool: the page is served on this machine, the address bar
//! is read to check the site, the password reaches the field, and the Bot never reads it back.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use anybot_screen::Screen;
use anybot_tools::test_support::AcceptAll;
use anybot_tools::{
    BoxFuture, FillInfo, Fills, Gate, GateCall, Permit, PermitCheck, ToolContext, ToolOutput,
    Verdict,
};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use crate::harness::{Eval, title_of};

/// The password: punctuation and capitals, so every key has to arrive.
const VALUE: &str = "Kp9-real!Pass#2";

fn page() -> String {
    format!(
        r#"<!doctype html><meta charset=utf-8><title>Sign in</title>
<form onsubmit="event.preventDefault();document.title=(pw.value==='{VALUE}')?'right':'wrong:'+pw.value.length">
<p><input id=pw type=password aria-label="Password" style="font-size:30px"></p>
<p><button style="font-size:30px">Log in</button></p></form>"#
    )
}

/// Serve the sign-in page on 127.0.0.1 until the test ends; its address.
async fn serve() -> String {
    let Ok(listener) = tokio::net::TcpListener::bind("127.0.0.1:0").await else {
        unreachable!("no port for the page");
    };
    let port = listener.local_addr().map(|a| a.port()).unwrap_or(0);
    tokio::spawn(async move {
        while let Ok((mut s, _)) = listener.accept().await {
            let mut buf = [0u8; 2048];
            let _ = s.read(&mut buf).await;
            let body = page();
            let head = format!(
                "HTTP/1.1 200 OK\r\ncontent-type: text/html; charset=utf-8\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                body.len()
            );
            let _ = s.write_all(head.as_bytes()).await;
            let _ = s.write_all(body.as_bytes()).await;
        }
    });
    format!("http://127.0.0.1:{port}/signin")
}

/// One login, number 7, saved for 127.0.0.1.
struct Safe;

impl Fills for Safe {
    fn info<'a>(
        &'a self,
        _ctx: &'a ToolContext,
        id: i64,
    ) -> BoxFuture<'a, Result<Option<FillInfo>, String>> {
        Box::pin(async move {
            Ok((id == 7).then(|| FillInfo {
                name: "Test site".into(),
                kind: "login".into(),
                sites: vec!["127.0.0.1".into()],
            }))
        })
    }

    fn reveal<'a>(
        &'a self,
        _ctx: &'a ToolContext,
        _id: i64,
        field: &'a str,
        _purpose: &'a str,
    ) -> BoxFuture<'a, Result<Option<String>, String>> {
        Box::pin(async move { Ok((field == "password").then(|| VALUE.to_owned())) })
    }
}

/// Lets everything through and keeps what it was asked about filling.
#[derive(Default)]
struct Seen(Mutex<Vec<Value>>);

impl Gate for Seen {
    fn check<'a>(&'a self, call: &'a GateCall) -> BoxFuture<'a, Verdict> {
        Box::pin(async move {
            if call.category.as_deref() == Some("secret") {
                self.0
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(call.args.clone());
            }
            Verdict::Allow(Permit::unchecked())
        })
    }
}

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

fn filled_unseen(o: &ToolOutput) -> Result<(), String> {
    if o.is_error {
        return Err(o.text.clone());
    }
    if o.text.contains(VALUE) {
        return Err("the password came back to the Bot".into());
    }
    Ok(())
}

fn refused(o: &ToolOutput) -> Result<(), String> {
    if o.is_error {
        Ok(())
    } else {
        Err(format!("a placeholder was typed: {}", o.text))
    }
}

/// Open the page, refuse a `{{secret:…}}` placeholder, fill the saved password, log in, close the tab.
pub async fn fill_login(e: &mut Eval) {
    let gate = Arc::new(Seen::default());
    let check: Arc<dyn PermitCheck> = Arc::new(AcceptAll);
    e.tool = Screen::new(e.native.clone(), gate.clone())
        .with_fills(Arc::new(Safe))
        .tools(&check)
        .remove(0);
    let url = serve().await;
    let args = json!({"action":"open_app","app":"chromium","file":url});
    e.step("open browser on the sign-in page", args, any).await;
    tokio::time::sleep(Duration::from_millis(2500)).await;
    let look = json!({"action":"screenshot"});
    e.step("look at the page", look.clone(), title_has("Sign in"))
        .await;
    let wrong = json!({"action":"type","name":"Password","text":"{{secret:7}}"});
    let out = e.step("a placeholder is not typed", wrong, any).await;
    // the step is meant to be refused: an error that names the right way is the pass
    let ok = refused(&out).is_ok() && out.text.contains("secret");
    e.mark_last(ok, "refused, as it should be");
    let fill = json!({"action":"type","name":"Password","secret":7});
    e.step("fill the saved password", fill, filled_unseen).await;
    // the gate is asked once; whether the site counts as listed depends on the desktop reading the address bar
    // (this Linux driver gives no field text, so it is unknown here and a person is asked every time)
    let asked = gate.0.lock().map(|a| a.clone()).unwrap_or_default();
    let once = asked.len() == 1 && asked[0]["secret"] == json!(7);
    let typed = e.rows.last().is_some_and(|r| r.ok);
    e.mark_last(typed && once, &format!("gate was told {asked:?}"));
    e.step("log in", json!({"action":"key","key":"Return"}), any)
        .await;
    e.step("the page got the right password", look, title_has("right"))
        .await;
    e.step("close the tab", json!({"action":"key","key":"ctrl+w"}), any)
        .await;
}
