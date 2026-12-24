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

mod keys;
#[cfg(test)]
mod tests;

/// Which threads' browsers the person is driving, and who waits for them to finish.
#[derive(Default)]
pub(crate) struct Taken {
    threads: StdMutex<HashSet<i64>>,
    released: Notify,
    pub(crate) own: crate::pool::Own,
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
    pub async fn wait_released(&self, ctx: &ToolContext) {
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

/// The modifier keys held, as the bits CDP wants (alt 1, ctrl 2, meta 4, shift 8).
fn modifiers(v: &Value) -> u32 {
    let names = v.get("mods").and_then(Value::as_array);
    names
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .fold(0, |bits, name| {
            bits | match name {
                "alt" => 1,
                "ctrl" => 2,
                "meta" => 4,
                "shift" => 8,
                _ => 0,
            }
        })
}

/// The mouse button of an input and its bit in `buttons`.
fn button(v: &Value) -> (&'static str, u32) {
    if v.get("button").and_then(Value::as_str) == Some("right") {
        ("right", 2)
    } else {
        ("left", 1)
    }
}

/// `Input.dispatchMouseEvent` for `move` (with the buttons held, so a drag selects), `down` and `up`.
fn mouse(kind: &str, v: &Value) -> Value {
    let (name, bit) = button(v);
    let (cdp, held, which) = match kind {
        "move" => {
            let held = num(v, "buttons") as u32;
            let which = if held & 1 != 0 {
                "left"
            } else if held & 2 != 0 {
                "right"
            } else {
                "none"
            };
            ("mouseMoved", held, which)
        }
        "down" => ("mousePressed", bit, name),
        _ => ("mouseReleased", 0, name),
    };
    json!({
        "type": cdp, "x": num(v, "x"), "y": num(v, "y"), "button": which, "buttons": held,
        "clickCount": if kind == "move" { 0 } else { (num(v, "count") as u32).max(1) },
        "modifiers": modifiers(v),
    })
}

/// The longest one input of the person may take; a page that does not answer by then is not waited for,
/// so the next input goes on (#545).
const PERSON_INPUT_MAX: std::time::Duration = std::time::Duration::from_secs(3);

/// Forward one input of the person to `page`: `move`, `down`, `up`, `wheel`, `key` or `text`.
pub async fn send_input(page: &Page, v: &Value) -> Result<()> {
    tokio::time::timeout(PERSON_INPUT_MAX, forward(page, v))
        .await
        .map_err(|_| Error::Timeout("input".to_owned()))?
}

async fn forward(page: &Page, v: &Value) -> Result<()> {
    let kind = v.get("type").and_then(Value::as_str).unwrap_or_default();
    if matches!(kind, "down" | "key" | "text") {
        page.state().touched_by_person();
    }
    match kind {
        "move" | "up" => page.input("Input.dispatchMouseEvent", mouse(kind, v)).await,
        "down" => {
            // the pointer is there before it presses, as with a real mouse
            page.input("Input.dispatchMouseEvent", mouse("move", v))
                .await?;
            page.input("Input.dispatchMouseEvent", mouse(kind, v)).await
        }
        "wheel" => {
            let ev = json!({
                "type": "mouseWheel", "x": num(v, "x"), "y": num(v, "y"),
                "deltaX": num(v, "dx"), "deltaY": num(v, "dy"), "modifiers": modifiers(v),
            });
            page.input("Input.dispatchMouseEvent", ev).await
        }
        "key" => {
            let key = v.get("key").and_then(Value::as_str).unwrap_or_default();
            if key.is_empty() {
                return Err(Error::Other("no key".to_owned()));
            }
            let (down, up) = keys::events(key, modifiers(v));
            page.input("Input.dispatchKeyEvent", down).await?;
            page.input("Input.dispatchKeyEvent", up).await
        }
        "text" => {
            let text = v.get("text").and_then(Value::as_str).unwrap_or_default();
            page.input("Input.insertText", json!({ "text": text }))
                .await
        }
        other => Err(Error::Other(format!("unknown input {other}"))),
    }
}
