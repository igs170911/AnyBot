//! Typing on a desktop whose clipboard comes with our own input (GNOME): the driver has none there, and a key the
//! keyboard does not have is dropped by the desktop without a word.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use anybot_screen::{Clipboard, Error, NotReady, Result};

/// The clipboard of such a desktop, and the program that pastes from it.
#[derive(Default)]
pub(crate) struct Board {
    text: Mutex<String>,
    /// The person did not allow it.
    closed: bool,
    /// How long after the key the program comes for the text; `None`: never.
    late: Option<Duration>,
    /// The desktop tells when the text was taken; it reads what is put there itself too, this long after.
    tells: Option<Duration>,
    now: Mutex<Now>,
}

/// What is going on at the clipboard.
#[derive(Default)]
struct Now {
    /// The key was pressed with these modifiers; when the program comes for the text.
    asked: Option<(u32, Instant)>,
    /// What it got.
    got: Option<String>,
    taken: u64,
    /// When the desktop reads what was put there.
    own: Vec<Instant>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Board {
    pub(crate) fn text(&self) -> String {
        lock(&self.text).clone()
    }

    /// What there is on it when the program comes is what it gets.
    fn go_on(&self) -> MutexGuard<'_, Now> {
        let mut now = lock(&self.now);
        if let Some((mods, _)) = now.asked.take_if(|(_, at)| *at <= Instant::now()) {
            now.got = Some(format!("paste {mods} {}", self.text()));
            now.taken += 1;
        }
        now
    }

    /// The key that pastes was pressed.
    pub(crate) fn paste(&self, mods: u32) -> Result<()> {
        lock(&self.now).asked = self.late.map(|l| (mods, Instant::now() + l));
        Ok(())
    }

    /// What was pasted since the last time.
    pub(crate) fn pasted(&self) -> Option<String> {
        self.go_on().got.take()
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
        let mut now = self.go_on();
        now.own.extend(self.tells.map(|own| Instant::now() + own));
        *lock(&self.text) = text.to_owned();
        Ok(())
    }
    fn taken(&self) -> Option<u64> {
        self.tells?;
        let now = self.go_on();
        let own = now.own.iter().filter(|at| **at <= Instant::now()).count();
        Some(now.taken + own as u64)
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
        let board = Board {
            closed,
            late: Some(Duration::ZERO),
            ..Board::default()
        };
        typed_on(text, front, board, named).await
    }

    fn browser() -> App {
        App {
            program: "Chromium".into(),
            title: "Threads".into(),
        }
    }

    async fn typed_on(
        text: &str,
        front: App,
        board: Board,
        named: bool,
    ) -> (Result<()>, Arc<FakeInput>) {
        let d = dir("paste-own");
        let input = Arc::new(FakeInput {
            front: Some(front),
            board: Some(Board {
                text: Mutex::new("mine".to_owned()),
                ..board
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

        // INV-screen-14: 12-31, an address was asked for and the comment another Bot had left on the clipboard came,
        // as the page was still loading when the old text was put back
        #[test]
        fn a_busy_program_gets_the_text_that_was_typed_and_only_then_the_enter(
            text in "[a你🙂]{2,4}(\n[b好]{1,3})?\n?",
            late in 0u64..1500,
            own in 0u64..120,
            in_browser in any::<bool>(),
            named in any::<bool>(),
        ) {
            let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
            let board = Board {
                late: Some(Duration::from_millis(late)),
                tells: Some(Duration::from_millis(own)),
                ..Board::default()
            };
            let front = if in_browser { browser() } else { writer() };
            let (did, input) = rt.block_on(typed_on(&text, front, board, named));
            prop_assert_eq!(did, Ok(()));
            prop_assert_eq!(arrived(&input), text);
            prop_assert_eq!(input.board.as_ref().map(Board::text), Some("mine".to_owned()));
        }
    }

    // INV-screen-14: it is said, no Enter is pressed, and should the program still come it gets this text, not the old one
    #[tokio::test]
    async fn a_program_that_does_not_come_for_the_text_is_told_and_never_gets_the_old_one() {
        let board = Board {
            tells: Some(Duration::ZERO),
            ..Board::default()
        };
        let (did, input) = typed_on("https://a.tw/b\n", browser(), board, true).await;
        assert_eq!(did, Err(Error::NotReady(NotReady::new("not_taken"))));
        assert!(!input.calls().iter().any(|c| c.starts_with("key 0 0xff0d")));
        assert_eq!(input.board.as_ref().unwrap().text(), "https://a.tw/b");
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
