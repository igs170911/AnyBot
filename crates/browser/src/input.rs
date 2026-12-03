//! The person's hands on the Bot's tab (FR-br-14): "我來操作" pauses the Bot's next browser step and
//! forwards the mouse and keyboard from the live view until it is handed back.

use std::collections::HashSet;
use std::sync::Mutex as StdMutex;

use serde_json::{Value, json};
use tokio::sync::Notify;

use anybot_tools::ToolContext;

use crate::error::{Error, Result};
use crate::page::Page;
use crate::pool::Browser;

#[cfg(test)]
mod tests;

/// Which threads' browsers the person is driving, and who waits for them to finish.
#[derive(Default)]
pub(crate) struct Taken {
    threads: StdMutex<HashSet<i64>>,
    released: Notify,
}

impl Taken {
    fn lock(&self) -> std::sync::MutexGuard<'_, HashSet<i64>> {
        self.threads
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

impl Browser {
    /// Take the thread's browser into the person's hands (`true`) or give it back (`false`).
    pub fn set_taken(&self, thread_id: i64, taken: bool) {
        let t = self.taken();
        if taken {
            t.lock().insert(thread_id);
        } else {
            t.lock().remove(&thread_id);
            t.released.notify_waiters();
        }
    }

    /// Whether the person is driving the thread's browser.
    pub fn is_taken(&self, thread_id: i64) -> bool {
        self.taken().lock().contains(&thread_id)
    }

    /// Wait while the person drives this call's thread; ends at once when the user stops the turn.
    pub(crate) async fn wait_released(&self, ctx: &ToolContext) {
        let mut ctx = ctx.clone();
        loop {
            let wake = self.taken().released.notified();
            tokio::pin!(wake);
            // register before looking, so a hand-back between the two is not missed
            wake.as_mut().enable();
            if !self.is_taken(ctx.thread_id) {
                return;
            }
            tokio::select! {
                () = &mut wake => {}
                () = ctx.cancelled() => return,
            }
        }
    }
}

fn num(v: &Value, key: &str) -> f64 {
    v.get(key).and_then(Value::as_f64).unwrap_or(0.0)
}

fn mouse(kind: &str, v: &Value, buttons: u32) -> Value {
    let moving = kind == "mouseMoved";
    json!({
        "type": kind, "x": num(v, "x"), "y": num(v, "y"),
        "button": if moving { "none" } else { "left" }, "buttons": buttons,
        "clickCount": u32::from(!moving),
    })
}

/// Forward one input of the person to `page`: `click`, `move`, `wheel`, `key` or `text`.
pub async fn send_input(page: &Page, v: &Value) -> Result<()> {
    let kind = v.get("type").and_then(Value::as_str).unwrap_or_default();
    if matches!(kind, "click" | "key" | "text") {
        page.state().touched_by_person();
    }
    match kind {
        "click" => {
            page.input("Input.dispatchMouseEvent", mouse("mouseMoved", v, 0))
                .await?;
            page.input("Input.dispatchMouseEvent", mouse("mousePressed", v, 1))
                .await?;
            page.input("Input.dispatchMouseEvent", mouse("mouseReleased", v, 0))
                .await
        }
        "move" => {
            page.input("Input.dispatchMouseEvent", mouse("mouseMoved", v, 0))
                .await
        }
        "wheel" => {
            let ev = json!({
                "type": "mouseWheel", "x": num(v, "x"), "y": num(v, "y"),
                "deltaX": num(v, "dx"), "deltaY": num(v, "dy"),
            });
            page.input("Input.dispatchMouseEvent", ev).await
        }
        "key" => {
            let key = v.get("key").and_then(Value::as_str).unwrap_or_default();
            if key.is_empty() {
                return Err(Error::Other("no key".to_owned()));
            }
            let text = if key.chars().count() == 1 { key } else { "" };
            let text = if key == "Enter" { "\r" } else { text };
            let down = json!({ "type": if text.is_empty() { "rawKeyDown" } else { "keyDown" }, "key": key, "text": text });
            page.input("Input.dispatchKeyEvent", down).await?;
            page.input(
                "Input.dispatchKeyEvent",
                json!({ "type": "keyUp", "key": key }),
            )
            .await
        }
        "text" => {
            let text = v.get("text").and_then(Value::as_str).unwrap_or_default();
            page.input("Input.insertText", json!({ "text": text }))
                .await
        }
        other => Err(Error::Other(format!("unknown input {other}"))),
    }
}
