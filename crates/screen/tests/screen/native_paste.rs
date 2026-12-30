//! Typing on a desktop whose clipboard comes with our own input (GNOME): the driver has none there, and a key the
//! keyboard does not have is dropped by the desktop without a word.

use std::sync::{Mutex, PoisonError};

use anybot_screen::{Clipboard, Error, NotReady, Result};

/// The clipboard of such a desktop.
#[derive(Default)]
pub(crate) struct Board {
    text: Mutex<String>,
    /// The person did not allow it.
    closed: bool,
}

impl Board {
    pub(crate) fn text(&self) -> String {
        self.text
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl Clipboard for Board {
    fn read(&self) -> Result<Option<String>> {
        Ok((!self.closed).then(|| self.text()))
    }
    fn write(&self, text: &str) -> Result<()> {
        if self.closed {
            return Err(Error::NotReady(NotReady::new("no_clipboard")));
        }
        *self.text.lock().unwrap_or_else(PoisonError::into_inner) = text.to_owned();
        Ok(())
    }
}

#[cfg(target_os = "linux")]
mod on_gnome {
    use std::sync::Arc;

    use anybot_screen::{Act, App, Backend};
    use proptest::prelude::*;

    use super::*;
    use crate::native::{FakeInput, dir, field, log, native, writer};

    /// Type `text` with the person's text on the clipboard: how it went, and the desktop after.
    async fn typed(
        text: &str,
        front: App,
        closed: bool,
        named: bool,
    ) -> (Result<()>, Arc<FakeInput>) {
        let d = dir("paste-own");
        let input = Arc::new(FakeInput {
            front: Some(front),
            board: Some(Board {
                text: Mutex::new("mine".to_owned()),
                closed,
            }),
            ..FakeInput::default()
        });
        let n = native(&d, Some(input.clone()));
        let did = n
            .act(Act::Type {
                text: text.to_owned(),
                into: named.then(field),
                replace: false,
            })
            .await;
        assert!(!log(&d).contains("clipboard"), "the driver has none here");
        (did, input)
    }

    /// What the program in front got, however it came.
    fn arrived(input: &FakeInput) -> String {
        let got = |c: &String| {
            if let Some(t) = c
                .strip_prefix("type ")
                .or_else(|| c.strip_prefix("paste 4 "))
            {
                return t.to_owned();
            }
            if c.starts_with("key 0 0xff0d") {
                "\n".to_owned()
            } else {
                String::new()
            }
        };
        input.calls().iter().map(got).collect()
    }

    proptest! {
        #![proptest_config(ProptestConfig { cases: ProptestConfig::default().cases.min(8), ..ProptestConfig::default() })]
        // INV-screen-14
        #[test]
        fn what_is_said_to_be_typed_has_arrived(
            text in "[a你🙂]{1,4}(\n[b好]{1,3})?",
            closed in prop::bool::weighted(0.3),
            named in any::<bool>(),
        ) {
            let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
            let (did, input) = rt.block_on(typed(&text, writer(), closed, named));
            if closed && !text.is_ascii() {
                prop_assert_eq!(did, Err(Error::NotReady(NotReady::new("no_clipboard"))));
            } else {
                prop_assert_eq!(did, Ok(()));
                prop_assert_eq!(arrived(&input), text);
            }
            prop_assert_eq!(input.board.as_ref().map(Board::text), Some("mine".to_owned()));
        }
    }

    // INV-screen-14
    #[tokio::test]
    async fn a_terminal_is_pasted_into_with_its_own_key() {
        let terminal = App {
            program: "gnome-terminal-server".into(),
            title: "~".into(),
        };
        let (did, input) = typed("你好", terminal, false, false).await;
        assert_eq!(did, Ok(()));
        assert_eq!(input.calls(), ["paste 5 你好"]);
    }
    // INV-screen-14: 12-30, 27 of the 53 letters of an address typed key by key were taken by the screen reader, and
    // a Return between two lines sends the first alone where Return sends
    #[tokio::test]
    async fn a_browser_gets_all_lines_in_one_paste_also_where_no_field_is_named() {
        let browser = || App {
            program: "Chromium".into(),
            title: "Threads".into(),
        };
        for named in [false, true] {
            let (did, input) = typed("one\n二\nthree", browser(), false, named).await;
            assert_eq!(did, Ok(()));
            let pasted: Vec<String> = input.calls();
            assert_eq!(pasted.last().unwrap(), "paste 4 one\n二\nthree");
            let (did, input) = typed("https://a.tw/b\n", browser(), false, named).await;
            assert_eq!(did, Ok(()));
            let calls = input.calls();
            let last: Vec<&str> = calls.iter().rev().take(2).map(String::as_str).collect();
            assert!(last[0].starts_with("key 0 0xff0d"), "{calls:?}");
            assert_eq!(last[1], "paste 4 https://a.tw/b");
        }
        // the clipboard is not allowed: what the keyboard has keys for is still typed
        let (did, input) = typed("abc", browser(), true, false).await;
        assert_eq!((did, arrived(&input)), (Ok(()), "abc".to_owned()));
    }
}
