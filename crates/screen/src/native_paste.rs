//! Typing by pasting: long text and text a keyboard has no keys for (Chinese, emoji) goes onto the clipboard and is
//! pasted into the field named, the person's own clipboard text put back afterwards. A key per character takes about 20 ms on X11, and a
//! character without a key is typed by lending a spare key to it, which some programs never see. Terminals paste with
//! another key, so they are typed into a key at a time, as before. On GNOME the clipboard comes with our own input
//! (the driver has none there), and what the keyboard has no key for is always pasted, or said not to be typed
//! (INV-screen-14): the desktop drops such a key without a word.

use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};

use crate::backend::{Error, Result};
use crate::input::{Clipboard, Input};
use crate::keys::parse_combo;
use crate::native::Native;
use crate::native_act::on_input;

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

/// The key that pastes, and the one a terminal pastes with.
const PASTE: &str = "ctrl+v";
const TERMINAL_PASTE: &str = "ctrl+shift+v";

fn is_terminal(program: &str) -> bool {
    let p = program.to_ascii_lowercase();
    TERMINALS.iter().any(|t| p.contains(t))
}

/// Whether `text`, typed into the program `program`, is pasted rather than typed key by key.
pub(crate) fn pastes(text: &str, program: &str) -> bool {
    !is_terminal(program) && (text.chars().count() >= LONG || !text.is_ascii())
}

/// The person's clipboard text in the driver's answer, if there is any.
fn text_of(read: &Value) -> Option<String> {
    read.get("text")
        .and_then(Value::as_str)
        .filter(|t| !t.is_empty())
        .map(str::to_owned)
}

/// What was on the clipboard before, to be put back, and the key that pastes in the program in front.
pub(crate) struct Filled {
    old: Option<String>,
    key: &'static str,
}

fn parse(combo: &str) -> Result<crate::keys::Combo> {
    parse_combo(combo).ok_or_else(|| Error::Failed(format!("unknown key: {combo}")))
}

/// Do `f` with the clipboard that comes with `input`, off the async threads; `None` when it comes with none.
async fn with_own<T: Send + 'static>(
    input: &Arc<dyn Input>,
    f: impl FnOnce(&dyn Clipboard) -> Result<T> + Send + 'static,
) -> Option<Result<T>> {
    let i = input.clone();
    tokio::task::spawn_blocking(move || i.clipboard().map(f))
        .await
        .unwrap_or_else(|e| Some(Err(Error::Failed(e.to_string()))))
}

impl Native {
    /// The clipboard's text, if there is any.
    async fn copied(&self, input: &Arc<dyn Input>) -> Option<String> {
        if let Some(own) = with_own(input, |c| c.read()).await {
            return own.ok().flatten();
        }
        let args = json!({"include_text": true});
        let read = self.cua.call("clipboard_read", args).await.ok()?;
        text_of(&read.data)
    }

    async fn copy(&self, input: &Arc<dyn Input>, text: &str) -> Result<()> {
        let own = text.to_owned();
        if let Some(done) = with_own(input, move |c| c.write(&own)).await {
            return done;
        }
        let args = json!({"text": text});
        self.cua.call("clipboard_write", args).await.map(|_| ())
    }

    /// When `text`, typed into the program in front, is to be pasted (see [`pastes`]; into no field named only what the
    /// keyboard has no keys for): save the person's clipboard text and put the first line on the clipboard. An error
    /// when it can be neither typed nor pasted.
    pub(crate) async fn fill_clipboard(
        &self,
        input: &Arc<dyn Input>,
        text: &str,
        named: bool,
    ) -> Result<Option<Filled>> {
        if !cfg!(target_os = "linux") {
            return Ok(None);
        }
        let front = self.front_app().await.map(|a| a.program);
        let front = front.unwrap_or_default();
        let must = !input.has_keys_for(text);
        if !must && !(named && pastes(text, &front)) {
            return Ok(None);
        }
        let old = self.copied(input).await;
        let first = text.split('\n').next().unwrap_or(text);
        if !first.is_empty()
            && let Err(why) = self.copy(input, first).await
        {
            return if must { Err(why) } else { Ok(None) };
        }
        let key = if is_terminal(&front) {
            TERMINAL_PASTE
        } else {
            PASTE
        };
        Ok(Some(Filled { old, key }))
    }

    /// Put the person's clipboard text back.
    pub(crate) async fn put_back(&self, input: &Arc<dyn Input>, filled: Filled) {
        if let Some(old) = filled.old {
            let _ = self.copy(input, &old).await;
        }
    }

    /// Paste `text` (splitting on `\n` so each line break still sends Return), then put the old text back.
    pub(crate) async fn paste_lines(
        &self,
        input: &Arc<dyn Input>,
        text: &str,
        filled: Filled,
    ) -> Result<()> {
        let done = self.paste_each(input, text, filled.key).await;
        self.put_back(input, filled).await;
        done
    }

    async fn paste_each(&self, input: &Arc<dyn Input>, text: &str, key: &str) -> Result<()> {
        let (paste, enter) = (parse(key)?, parse("Return")?);
        for (n, line) in text.split('\n').enumerate() {
            if n > 0 {
                on_input(input, move |i| i.key(enter.mods, enter.keysym)).await?;
            }
            if line.is_empty() {
                continue;
            }
            if n > 0 {
                self.copy(input, line).await?;
            }
            on_input(input, move |i| i.key(paste.mods, paste.keysym)).await?;
            tokio::time::sleep(TAKE).await;
        }
        Ok(())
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
