//! Typing by pasting: long text and text a keyboard has no keys for (Chinese, emoji) goes onto the clipboard and is
//! pasted into the field named, the person's own clipboard text put back afterwards. A key per character takes about 20 ms on X11, and a
//! character without a key is typed by lending a spare key to it, which some programs never see. Terminals paste with
//! another key, so they are typed into a key at a time, as before.

use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};

use crate::backend::{Error, Result};
use crate::input::Input;
use crate::keys::parse_combo;
use crate::native::Native;

/// From how many characters typing is slower than pasting.
const LONG: usize = 30;
/// How long a program is given to take the pasted text from the clipboard before the old text goes back (the
/// program asks the clipboard's owner for it after the key, not with it).
const TAKE: Duration = Duration::from_millis(300);

/// Programs that paste with another key (ctrl+shift+v) or not at all.
const TERMINALS: &[&str] = &[
    "terminal",
    "konsole",
    "xterm",
    "tmux",
    "alacritty",
    "kitty",
    "wezterm",
    "tilix",
    "terminator",
    "urxvt",
    "rxvt",
    "foot",
    "st-256color",
    "ghostty",
    "console",
];

/// Whether `text`, typed into the program `program`, is pasted rather than typed key by key.
pub(crate) fn pastes(text: &str, program: &str) -> bool {
    let p = program.to_ascii_lowercase();
    if TERMINALS.iter().any(|t| p.contains(t)) {
        return false;
    }
    text.chars().count() >= LONG || !text.is_ascii()
}

/// The person's clipboard text in the driver's answer, if there is any.
fn text_of(read: &Value) -> Option<String> {
    read.get("text")
        .and_then(Value::as_str)
        .filter(|t| !t.is_empty())
        .map(str::to_owned)
}

impl Native {
    /// When `full`, typed into the program in front, is to be pasted (see [`pastes`]): save the person's clipboard
    /// text, put `first_line` on the clipboard (if non-empty) and return what to restore afterwards.
    pub(crate) async fn fill_clipboard_line(
        &self,
        full: &str,
        first_line: &str,
    ) -> Option<Option<String>> {
        if !cfg!(target_os = "linux") {
            return None;
        }
        let front = self
            .front_app()
            .await
            .map(|a| a.program)
            .unwrap_or_default();
        if !pastes(full, &front) {
            return None;
        }
        let before = self
            .cua
            .call("clipboard_read", json!({"include_text": true}))
            .await
            .ok()
            .and_then(|r| text_of(&r.data));
        if first_line.is_empty() {
            return Some(before);
        }
        self.cua
            .call("clipboard_write", json!({"text": first_line}))
            .await
            .ok()
            .map(|_| before)
    }

    /// Paste `text` (splitting on `\n` so each line break still sends Return), then put `old` back.
    pub(crate) async fn paste_lines_and_restore(
        &self,
        input: &Arc<dyn Input>,
        text: &str,
        old: Option<String>,
    ) -> Result<()> {
        let paste =
            parse_combo("ctrl+v").ok_or_else(|| Error::Failed("unknown key: ctrl+v".into()))?;
        let enter =
            parse_combo("Return").ok_or_else(|| Error::Failed("unknown key: Return".into()))?;
        let mut lines = text.split('\n').peekable();
        let mut first = true;
        let mut result = Ok(());
        while let Some(line) = lines.next() {
            if !line.is_empty() {
                if !first {
                    let _ = self
                        .cua
                        .call("clipboard_write", json!({"text": line}))
                        .await;
                }
                let i = input.clone();
                result = tokio::task::spawn_blocking(move || i.key(paste.mods, paste.keysym))
                    .await
                    .map_err(|e| Error::Failed(e.to_string()))
                    .and_then(|r| r);
                if result.is_err() {
                    break;
                }
                tokio::time::sleep(TAKE).await;
            }
            first = false;
            if lines.peek().is_some() {
                let i = input.clone();
                result = tokio::task::spawn_blocking(move || i.key(enter.mods, enter.keysym))
                    .await
                    .map_err(|e| Error::Failed(e.to_string()))
                    .and_then(|r| r);
                if result.is_err() {
                    break;
                }
            }
        }
        if let Some(old) = old {
            let _ = self.cua.call("clipboard_write", json!({"text": old})).await;
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_text_and_text_without_keys_are_pasted_except_into_a_terminal() {
        assert!(!pastes("hello", "Google-chrome"));
        assert!(pastes("你好", "Google-chrome"));
        assert!(pastes(&"a".repeat(LONG), "soffice"));
        assert!(!pastes("你好", "Gnome-terminal"));
        assert!(!pastes(&"a".repeat(80), "kitty"));
        // multiline non-ASCII text is pasted line by line with Return between lines
        assert!(pastes("第一行\n第二行", "Google-chrome"));
    }

    #[test]
    fn only_clipboard_text_that_is_there_is_kept() {
        assert_eq!(text_of(&json!({"text": "mine"})), Some("mine".to_owned()));
        assert_eq!(text_of(&json!({"text": ""})), None);
        assert_eq!(text_of(&json!({"types": ["image/png"]})), None);
    }
}
