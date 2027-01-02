//! Typing by pasting: long text and text a keyboard has no keys for (Chinese, emoji) goes onto the clipboard and is
//! pasted into the field named, the person's own clipboard text put back afterwards. A key per character takes about 20 ms on X11, and a
//! character without a key is typed by lending a spare key to it, which some programs never see. Terminals paste with
//! another key, so they are typed into a key at a time, as before. On GNOME the clipboard comes with our own input
//! (the driver has none there), and what the keyboard has no key for is always pasted, or said not to be typed
//! (INV-screen-14): the desktop drops such a key without a word.

use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::backend::{Element, Error, NotReady, Result};
use crate::input::{Clipboard, Input};
use crate::keys::parse_combo;
use crate::native::Native;
use crate::native_act::{is_browser, on_input};

/// From how many characters typing is slower than pasting.
const LONG: usize = 30;
/// How long a program is given to take the pasted text from the clipboard before the old text goes back (the
/// program asks the clipboard's owner for it after the key, not with it).
const TAKE: Duration = Duration::from_millis(300);
/// How much longer a busy program is waited for where the desktop tells when it took the text (12-31: a page still
/// loading came for an address after the old text was back, and got the comment another Bot had left there).
const TAKES_AT_MOST: Duration = Duration::from_secs(4);
/// How long the desktop itself is given to read what was put on the clipboard (it keeps a copy), so that this is not
/// taken for the program's reading.
const OWN_COPY: Duration = Duration::from_millis(200);
/// How often it is looked whether the text was taken.
const LOOK: Duration = Duration::from_millis(20);
/// The code of [`NotReady`] when it was not.
const NOT_TAKEN: &str = "not_taken";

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

/// Whether `text` is pasted into the browser `program` although it could be typed, where the clipboard is our own input's
/// (filling that never moves the focus): a screen reader takes keys for itself while a page loads (12-30: 27 of the 53
/// letters of an address were lost that way). A password is typed: it is not left on the clipboard.
fn pastes_in_browser(text: &str, program: &str, into: Option<&Element>) -> bool {
    let password = into.is_some_and(|e| e.role.to_lowercase().contains("password"));
    is_browser(program) && !password && text.trim_end_matches('\n').chars().count() > 1
}

/// What is pasted in one go, with Return between: a browser gets all lines at once, so that no Return sends the first
/// lines alone and no line can be lost; other programs get a line at a time.
fn parts(text: &str, at_once: bool) -> Vec<&str> {
    if !at_once {
        return text.split('\n').collect();
    }
    let body = text.trim_end_matches('\n');
    let ends = text.len() - body.len();
    std::iter::once(body)
        .chain(std::iter::repeat_n("", ends))
        .collect()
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
    /// All lines are pasted at once.
    at_once: bool,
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
    /// The clipboard's text as [`crate::backend::Backend::copied`] tells it.
    pub(crate) async fn on_clipboard(&self) -> Option<String> {
        let input = self.input.as_ref().filter(|_| cfg!(target_os = "linux"))?;
        self.copied(input).await
    }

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
        let before = self.taken(input).await;
        if let Some(done) = with_own(input, move |c| c.write(&own)).await {
            if let (Ok(()), Some(before)) = (&done, before) {
                self.until_taken(input, before, OWN_COPY).await;
            }
            return done;
        }
        let args = json!({"text": text});
        self.cua.call("clipboard_write", args).await.map(|_| ())
    }

    /// When `text`, typed into the program in front, is to be pasted (see [`pastes`] and [`pastes_in_browser`]; else into
    /// no field named only what the keyboard has no keys for): save the person's clipboard text and put the first line on the clipboard. An error
    /// when it can be neither typed nor pasted.
    pub(crate) async fn fill_clipboard(
        &self,
        input: &Arc<dyn Input>,
        text: &str,
        into: Option<&Element>,
    ) -> Result<Option<Filled>> {
        if !cfg!(target_os = "linux") {
            return Ok(None);
        }
        let front = self.front_app().await.map(|a| a.program);
        let front = front.unwrap_or_default();
        let must = !input.has_keys_for(text);
        let own = input.clipboard().is_some() && pastes_in_browser(text, &front, into);
        if !must && !own && !(into.is_some() && pastes(text, &front)) {
            return Ok(None);
        }
        let old = self.copied(input).await;
        let at_once = is_browser(&front);
        let first = parts(text, at_once)[0];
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
        Ok(Some(Filled { old, key, at_once }))
    }

    /// Put the person's clipboard text back.
    pub(crate) async fn put_back(&self, input: &Arc<dyn Input>, filled: Filled) {
        if let Some(old) = filled.old {
            let _ = self.copy(input, &old).await;
        }
    }

    /// How often our text was taken from the clipboard, where the desktop tells.
    async fn taken(&self, input: &Arc<dyn Input>) -> Option<u64> {
        with_own(input, |c| Ok(c.taken())).await?.ok().flatten()
    }

    /// Wait until the text was taken more than `before` times, `most` at the longest; whether it was.
    async fn until_taken(&self, input: &Arc<dyn Input>, before: u64, most: Duration) -> bool {
        let start = Instant::now();
        while self.taken(input).await == Some(before) {
            if start.elapsed() >= most {
                return false;
            }
            tokio::time::sleep(LOOK).await;
        }
        true
    }

    /// Press the key that pastes and wait until the program has the text: nothing else may be pressed and nothing else
    /// put on the clipboard before that (INV-screen-14).
    async fn paste(&self, input: &Arc<dyn Input>, key: &crate::keys::Combo) -> Result<()> {
        let (mods, keysym) = (key.mods, key.keysym);
        let before = self.taken(input).await;
        on_input(input, move |i| i.key(mods, keysym)).await?;
        tokio::time::sleep(TAKE).await;
        let Some(before) = before else {
            return Ok(());
        };
        if self.until_taken(input, before, TAKES_AT_MOST).await {
            Ok(())
        } else {
            Err(Error::NotReady(NotReady::new(NOT_TAKEN)))
        }
    }

    /// Paste `text` (see [`parts`]), then put the old text back; not when the program has not come for ours: it may
    /// still do, and must not get another text then.
    pub(crate) async fn paste_lines(
        &self,
        input: &Arc<dyn Input>,
        text: &str,
        filled: Filled,
    ) -> Result<()> {
        let parts = parts(text, filled.at_once);
        let done = self.paste_each(input, &parts, filled.key).await;
        if !matches!(&done, Err(Error::NotReady(why)) if why.code == NOT_TAKEN) {
            self.put_back(input, filled).await;
        }
        done
    }

    async fn paste_each(&self, input: &Arc<dyn Input>, parts: &[&str], key: &str) -> Result<()> {
        let (paste, enter) = (parse(key)?, parse("Return")?);
        for (n, line) in parts.iter().enumerate() {
            if n > 0 {
                on_input(input, move |i| i.key(enter.mods, enter.keysym)).await?;
            }
            if line.is_empty() {
                continue;
            }
            if n > 0 {
                self.copy(input, line).await?;
            }
            self.paste(input, &paste).await?;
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
    fn a_browser_gets_all_lines_at_once_and_another_program_one_at_a_time() {
        assert_eq!(parts("一\n\n二\n", true), ["一\n\n二", ""]);
        assert_eq!(parts("https://a.tw", true), ["https://a.tw"]);
        assert_eq!(parts("\n", true), ["", ""]);
        assert_eq!(parts("一\n二\n", false), ["一", "二", ""]);
    }

    #[test]
    fn short_words_are_pasted_into_a_browser_but_not_a_password_or_one_letter() {
        let field = |role: &str| Element {
            role: role.into(),
            ..Element::default()
        };
        assert!(pastes_in_browser("abc\n", "Chromium", None));
        assert!(pastes_in_browser("abc", "Chromium", Some(&field("entry"))));
        assert!(!pastes_in_browser(
            "abc",
            "Chromium",
            Some(&field("password text"))
        ));
        assert!(!pastes_in_browser("a", "Chromium", None));
        assert!(!pastes_in_browser("abc", "Gedit", None));
    }

    #[test]
    fn only_clipboard_text_that_is_there_is_kept() {
        assert_eq!(text_of(&json!({"text": "mine"})), Some("mine".to_owned()));
        assert_eq!(text_of(&json!({"text": ""})), None);
        assert_eq!(text_of(&json!({"types": ["image/png"]})), None);
    }
}
