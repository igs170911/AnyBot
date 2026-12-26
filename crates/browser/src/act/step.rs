//! Acting on the page: click, hover, type, press, select, scroll, dialog.

use anybot_tools::{ToolContext, ToolOutput};
use serde_json::{Value, json};

use super::nav::page_of;
use super::{Snapshot, arg, int, report};
use crate::error::{Error, Result};
use crate::page::Page;
use crate::pool::Browser;
use crate::send::{self, How};
use crate::words;

const TARGET: &str = include_str!("../js/target.js");
const FILL: &str = include_str!("../js/fill.js");
const CHOOSE: &str = include_str!("../js/choose.js");
const VALUE: &str = include_str!("../js/value.js");

/// The element an action means, found and scrolled into view.
pub struct Target {
    /// Its number.
    pub id: u64,
    /// Where its middle is, in the page's own pixels.
    pub x: f64,
    /// Where its middle is, in the page's own pixels.
    pub y: f64,
    /// Its name as a person reads it.
    pub label: String,
    /// Whether it takes typed text.
    pub editable: bool,
    /// Whether it is disabled.
    pub disabled: bool,
}

fn f(v: &Value, k: &str) -> f64 {
    v.get(k).and_then(Value::as_f64).unwrap_or(0.0)
}

/// Find the element `args` names (`id`, else `text`).
pub async fn locate(page: &Page, args: &Value) -> Result<Target> {
    let id = int(args, "id");
    let text = arg(args, "text");
    let opts = json!({ "id": id, "text": text });
    let v = page.script(TARGET, &opts).await?;
    if v.get("found").and_then(Value::as_bool) != Some(true) {
        return Err(match (id, text) {
            (Some(n), _) => Error::NoElement(n.to_string(), true),
            (None, Some(t)) => Error::NoElement(t.to_owned(), false),
            (None, None) => Error::Other(words::need("id")),
        });
    }
    Ok(Target {
        id: v.get("id").and_then(Value::as_u64).unwrap_or(0),
        x: f(&v, "x"),
        y: f(&v, "y"),
        label: v
            .get("label")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned(),
        editable: v.get("editable").and_then(Value::as_bool) == Some(true),
        disabled: v.get("disabled").and_then(Value::as_bool) == Some(true),
    })
}

async fn mouse(page: &Page, kind: &str, t: &Target, button: &str, count: u32) -> Result<()> {
    let p = json!({ "type": kind, "x": t.x, "y": t.y, "button": button, "clickCount": count });
    page.input("Input.dispatchMouseEvent", p).await
}

/// One click of the left button. The move comes first, as from a real mouse:
/// a page that is still busy drawing loses a press that comes without it.
pub(super) async fn left_click(page: &Page, t: &Target) -> Result<()> {
    mouse(page, "mouseMoved", t, "none", 0).await?;
    mouse(page, "mousePressed", t, "left", 1).await?;
    mouse(page, "mouseReleased", t, "left", 1).await
}

/// Ask the gate about the button or field by its own words, when the model
/// named it by number: a call that gave the words was judged with the call (FR-br-12).
async fn ask_label(page: &Page, action: &str, args: &Value, label: &str) -> Result<()> {
    if arg(args, "text").is_some() {
        return Ok(());
    }
    page.ask(action, label).await.map_err(Error::Other)
}

/// Click; says whether the page moved (a dialog that opened counts).
async fn click(
    browser: &Browser,
    page: &Page,
    args: &Value,
    ctx: &ToolContext,
) -> Result<(String, bool)> {
    let t = locate(page, args).await?;
    if t.disabled {
        return Err(Error::Other(words::is_disabled(&t.label)));
    }
    let how = How::Click {
        word: send::is_send_word(&t.label),
    };
    let sending = send::before(browser, page, ctx, how, &t.label).await?;
    // a post was asked about once as a post; the gate left a click named by a send word to be judged here (INV-br-4)
    if sending.is_none() {
        if arg(args, "text").is_some_and(send::is_send_word) {
            page.ask("click", &t.label).await.map_err(Error::Other)?;
        } else {
            ask_label(page, "click", args, &t.label).await?;
        }
    }
    let before = Snapshot::of(page).await;
    left_click(page, &t).await?;
    let out = report(page, &before).await;
    let moved = page.state().dialog().is_some() || Snapshot::of(page).await.moved_since(&before);
    Ok((finish(browser, page, sending, out).await?, moved))
}

/// The result of a step, with what the page showed after it if it sent something.
pub(super) async fn finish(
    browser: &Browser,
    page: &Page,
    sending: Option<send::Pending>,
    out: String,
) -> Result<String> {
    match sending {
        Some(p) => send::after(browser, page, p, out).await,
        None => Ok(out),
    }
}

async fn hover(page: &Page, args: &Value) -> Result<String> {
    let t = locate(page, args).await?;
    let before = Snapshot::of(page).await;
    mouse(page, "mouseMoved", &t, "none", 0).await?;
    Ok(report(page, &before).await)
}

/// The CDP description of the key named `name`: (key, code, key code, text).
fn key_of(name: &str) -> Option<(String, String, u32, String)> {
    let named = |k: &str, c: &str, vk: u32, text: &str| {
        Some((k.to_owned(), c.to_owned(), vk, text.to_owned()))
    };
    match name.to_lowercase().as_str() {
        "enter" | "return" => named("Enter", "Enter", 13, "\r"),
        "tab" => named("Tab", "Tab", 9, ""),
        "escape" | "esc" => named("Escape", "Escape", 27, ""),
        "backspace" => named("Backspace", "Backspace", 8, ""),
        "delete" => named("Delete", "Delete", 46, ""),
        "arrowdown" | "down" => named("ArrowDown", "ArrowDown", 40, ""),
        "arrowup" | "up" => named("ArrowUp", "ArrowUp", 38, ""),
        "arrowleft" | "left" => named("ArrowLeft", "ArrowLeft", 37, ""),
        "arrowright" | "right" => named("ArrowRight", "ArrowRight", 39, ""),
        "home" => named("Home", "Home", 36, ""),
        "end" => named("End", "End", 35, ""),
        "pageup" => named("PageUp", "PageUp", 33, ""),
        "pagedown" => named("PageDown", "PageDown", 34, ""),
        "space" | " " => named(" ", "Space", 32, " "),
        _ => {
            let mut chars = name.chars();
            let c = chars.next().filter(|_| chars.next().is_none())?;
            let up = c.to_ascii_uppercase();
            let vk = if up.is_ascii_alphanumeric() {
                u32::from(up)
            } else {
                0
            };
            Some((c.to_string(), format!("Key{up}"), vk, c.to_string()))
        }
    }
}

/// A key with modifiers ("ctrl+a", "shift+Tab"): the CDP modifier bits and the key; a key held with
/// alt, ctrl or meta types no character.
fn combo_of(name: &str) -> Option<(u32, (String, String, u32, String))> {
    let parts: Vec<&str> = name.split('+').map(str::trim).collect();
    let (last, mods) = match parts.split_last() {
        // "+" itself, or a combo ending in "+" ("ctrl++")
        Some((l, m)) if l.is_empty() && name.ends_with('+') => {
            ("+", &m[..m.len().saturating_sub(1)])
        }
        Some((l, m)) => (*l, m),
        None => return None,
    };
    let mut bits = 0;
    for m in mods {
        bits |= match m.to_lowercase().as_str() {
            "alt" | "option" => 1,
            "ctrl" | "control" => 2,
            "cmd" | "meta" | "command" => 4,
            "shift" => 8,
            _ => return None,
        };
    }
    let (k, code, vk, text) = key_of(last)?;
    let text = if bits & 7 == 0 { text } else { String::new() };
    Some((bits, (k, code, vk, text)))
}

async fn key(page: &Page, name: &str) -> Result<()> {
    let (bits, (k, code, vk, text)) =
        combo_of(name).ok_or_else(|| Error::Other(words::bad_key(name)))?;
    let base = json!({ "key": k, "code": code, "windowsVirtualKeyCode": vk, "modifiers": bits });
    let mut down = base.clone();
    down["type"] = json!(if text.is_empty() {
        "rawKeyDown"
    } else {
        "keyDown"
    });
    if !text.is_empty() {
        down["text"] = json!(text);
    }
    // macOS binds Ctrl+A to the start of the line. Keep the tool's select-all shortcut.
    if cfg!(target_os = "macos") && bits == 2 && code == "KeyA" {
        down["commands"] = json!(["selectAll"]);
    }
    page.input("Input.dispatchKeyEvent", down).await?;
    let mut up = base;
    up["type"] = json!("keyUp");
    page.input("Input.dispatchKeyEvent", up).await
}

/// Press Enter after a secret was filled in, as `type` with `submit` does.
pub(super) async fn press_enter(page: &Page) -> Result<()> {
    key(page, "Enter").await
}

async fn press(browser: &Browser, page: &Page, args: &Value, ctx: &ToolContext) -> Result<String> {
    let name = arg(args, "key").ok_or_else(|| Error::Other(words::need("key")))?;
    if combo_of(name).is_none() {
        return Err(Error::Other(words::bad_key(name)));
    }
    if args.get("id").is_some() || arg(args, "text").is_some() {
        let t = locate(page, args).await?;
        page.script(FILL, &json!({ "id": t.id, "clear": false }))
            .await?;
    }
    let sending = if combo_of(name).is_some_and(|(_, k)| k.0 == "Enter") {
        send::before(browser, page, ctx, How::Enter, name).await?
    } else {
        None
    };
    let before = Snapshot::of(page).await;
    key(page, name).await?;
    let out = report(page, &before).await;
    finish(browser, page, sending, out).await
}

async fn type_text(
    browser: &Browser,
    page: &Page,
    args: &Value,
    ctx: &ToolContext,
) -> Result<String> {
    let value = args
        .get("value")
        .and_then(Value::as_str)
        .ok_or_else(|| Error::Other(words::need("value")))?;
    let t = locate(page, args).await?;
    if !t.editable {
        return Err(Error::Other(words::not_editable(&t.label)));
    }
    ask_label(page, "type", args, &t.label).await?;
    let before = Snapshot::of(page).await;
    let clear = args.get("clear").and_then(Value::as_bool) != Some(false);
    page.script(FILL, &json!({ "id": t.id, "clear": clear }))
        .await?;
    // a paste: one event for the whole text, line breaks included
    page.cmd("Input.insertText", json!({ "text": value }))
        .await?;
    let mut sending = None;
    if args.get("submit").and_then(Value::as_bool) == Some(true) {
        sending = send::before(browser, page, ctx, How::Enter, &t.label).await?;
        key(page, "Enter").await?;
    }
    let mut out = report(page, &before).await;
    let now = page.script(VALUE, &json!({ "id": t.id })).await?;
    let secret = now.get("secret").and_then(Value::as_bool) == Some(true);
    let shown = if secret {
        words::FILLED.trim().to_owned()
    } else {
        now.get("value")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned()
    };
    out.push('\n');
    out.push_str(&words::field_now(&t.label, &shown));
    finish(browser, page, sending, out).await
}

async fn select(page: &Page, args: &Value) -> Result<String> {
    let value = arg(args, "value").ok_or_else(|| Error::Other(words::need("value")))?;
    let t = locate(page, args).await?;
    let before = Snapshot::of(page).await;
    let r = page
        .script(CHOOSE, &json!({ "id": t.id, "value": value }))
        .await?;
    if r.get("ok").and_then(Value::as_bool) != Some(true) {
        let list: Vec<&str> = r
            .get("options")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        return Err(Error::Other(if list.is_empty() {
            words::SELECT_ONLY.to_owned()
        } else {
            words::no_option(value, &list.join("、"))
        }));
    }
    let chosen = r.get("chosen").and_then(Value::as_str).unwrap_or("");
    let out = report(page, &before).await;
    Ok(format!("{}\n{out}", words::selected(&t.label, chosen)))
}

async fn scroll(page: &Page, args: &Value) -> Result<String> {
    let dir = arg(args, "direction").unwrap_or("down");
    let js = match dir {
        "up" => "window.scrollBy(0, -window.innerHeight * 0.8)",
        "top" => "window.scrollTo(0, 0)",
        "bottom" => "window.scrollTo(0, document.documentElement.scrollHeight)",
        _ => "window.scrollBy(0, window.innerHeight * 0.8)",
    };
    let before = Snapshot::of(page).await;
    page.evaluate(js).await?;
    let pos = page
        .evaluate(
            "[Math.round(window.scrollY), Math.round(document.documentElement.scrollHeight - window.innerHeight)]",
        )
        .await?;
    let n = |i: usize| pos.get(i).and_then(Value::as_i64).unwrap_or(0);
    let out = report(page, &before).await;
    Ok(format!("{}\n{out}", words::scrolled(n(0), n(1).max(0))))
}

async fn dialog(page: &Page, args: &Value) -> Result<String> {
    if page.state().dialog().is_none() {
        return Err(Error::Other(words::DIALOG_NONE.to_owned()));
    }
    let accept = args.get("accept").and_then(Value::as_bool) != Some(false);
    let before = Snapshot::of(page).await;
    let mut p = json!({ "accept": accept });
    if let Some(text) = args.get("prompt").and_then(Value::as_str) {
        p["promptText"] = json!(text);
    }
    page.cmd("Page.handleJavaScriptDialog", p).await?;
    let out = report(page, &before).await;
    Ok(format!("{}\n{out}", words::dialog_answered(accept)))
}

/// Run one of click, hover, type, press, select, scroll, dialog.
pub async fn run(
    browser: &Browser,
    action: &str,
    args: &Value,
    ctx: &ToolContext,
) -> Result<ToolOutput> {
    if action == "type" && args.get("secret").is_some() && browser.fills().is_none() {
        return Err(Error::Other(words::NO_VAULT.to_owned()));
    }
    let page = page_of(browser, args, ctx).await?;
    // a dialog that is open blocks every step except answering it
    if action != "dialog" && page.state().dialog().is_some() {
        return Err(Error::Dialog);
    }
    let (text, moved) = match action {
        "click" => {
            let (text, moved) = click(browser, &page, args, ctx).await?;
            (text, Some(moved))
        }
        "hover" => (hover(&page, args).await?, None),
        "type" if args.get("secret").is_some() => {
            (super::secret::fill(browser, &page, args, ctx).await?, None)
        }
        "type" => (type_text(browser, &page, args, ctx).await?, None),
        "press" => (press(browser, &page, args, ctx).await?, None),
        "select" => (select(&page, args).await?, None),
        "scroll" => (scroll(&page, args).await?, None),
        _ => (dialog(&page, args).await?, None),
    };
    let out = ToolOutput::ok(text);
    Ok(match moved {
        Some(false) => out.with_detail(json!({ "effect": "none" })),
        _ => out,
    })
}

#[cfg(test)]
mod tests {
    use super::{combo_of, key_of};

    #[test]
    fn keys_are_known_by_name_or_as_one_character() {
        assert_eq!(key_of("Enter").map(|k| k.2), Some(13));
        assert_eq!(key_of("down").map(|k| k.0), Some("ArrowDown".to_owned()));
        assert_eq!(key_of("a").map(|k| k.1), Some("KeyA".to_owned()));
        assert!(key_of("NoSuchKey").is_none());
    }

    // #696 (after ab2): ctrl+a and the like are pressed as one key with modifiers, typing nothing
    #[test]
    fn a_key_with_modifiers_is_one_press_that_types_no_character() {
        let (bits, k) = combo_of("ctrl+a").unwrap();
        assert_eq!((bits, k.1.as_str(), k.3.as_str()), (2, "KeyA", ""));
        let (bits, k) = combo_of("Shift+Tab").unwrap();
        assert_eq!((bits, k.0.as_str()), (8, "Tab"));
        let (bits, k) = combo_of("shift+a").unwrap();
        assert_eq!((bits, k.3.as_str()), (8, "a"), "shift alone still types");
        assert_eq!(combo_of("Enter").map(|c| c.0), Some(0));
        assert_eq!(combo_of("+").map(|c| c.1.0), Some("+".to_owned()));
        assert_eq!(
            combo_of("ctrl++").map(|c| (c.0, c.1.0)),
            Some((2, "+".to_owned()))
        );
        assert!(combo_of("hyper+a").is_none());
        assert!(combo_of("ctrl+NoSuchKey").is_none());
    }
}
