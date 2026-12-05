//! Tests of the shared state: when the screen is read again, and how long typing is waited for.

use super::*;
use crate::backend::Rect;
use crate::frame::Frame;
use crate::test_support::FakeScreen;
use anybot_tools::BoxFuture;
use anybot_tools::test_support::AllowAll;

#[test]
fn typed_text_is_given_time_to_catch_up_in_proportion_and_other_actions_none() {
    let s = Screen::new(Arc::new(FakeScreen::demo()), Arc::new(AllowAll))
        .with_settle(Duration::from_millis(100));
    let wait = |text: &str| s.typing_wait(&json!({"action": "type", "text": text}));
    assert_eq!(wait(""), Duration::ZERO);
    assert_eq!(wait(&"x".repeat(20)), Duration::from_millis(100));
    assert_eq!(wait(&"x".repeat(1000)), Duration::from_millis(600));
    assert_eq!(s.typing_wait(&json!({"action": "key"})), Duration::ZERO);
}

/// A screen that shows the pictures it is given in turn: one list for full looks, one for quick ones; the last stays.
struct Script {
    reads: Mutex<Vec<Frame>>,
    glances: Mutex<Vec<Frame>>,
    read: AtomicU64,
}

fn next(list: &Mutex<Vec<Frame>>) -> Frame {
    let mut l = lock(list);
    if l.len() > 1 {
        l.remove(0)
    } else {
        l[0].clone()
    }
}

impl Script {
    fn new(reads: Vec<Frame>, glances: Vec<Frame>) -> Arc<Self> {
        Arc::new(Self {
            reads: Mutex::new(reads),
            glances: Mutex::new(glances),
            read: AtomicU64::new(0),
        })
    }
    fn reads(&self) -> u64 {
        self.read.load(Ordering::Relaxed)
    }
}

impl Backend for Script {
    fn status(&self) -> BoxFuture<'_, Status> {
        Box::pin(async { Status::Ready })
    }
    fn shot(&self) -> BoxFuture<'_, crate::backend::Result<Shot>> {
        Box::pin(async move {
            self.read.fetch_add(1, Ordering::Relaxed);
            Ok(Shot {
                frame: next(&self.reads),
                elements: Vec::new(),
                front: App::default(),
            })
        })
    }
    fn front(&self) -> BoxFuture<'_, crate::backend::Result<App>> {
        Box::pin(async { Ok(App::default()) })
    }
    fn act(&self, _: crate::backend::Act) -> BoxFuture<'_, crate::backend::Result<()>> {
        Box::pin(async { Ok(()) })
    }
    fn live(&self) -> BoxFuture<'_, crate::backend::Result<Frame>> {
        Box::pin(async move { Ok(next(&self.glances)) })
    }
}

fn plain() -> Frame {
    Frame::new(200, 100, [255; 4])
}

fn with(r: Rect) -> Frame {
    let mut f = plain();
    f.fill(r, [0, 0, 0, 255]);
    f
}

fn caret() -> Frame {
    with(Rect {
        x: 40,
        y: 10,
        w: 2,
        h: 20,
    })
}

fn dialog() -> Frame {
    with(Rect {
        x: 40,
        y: 10,
        w: 100,
        h: 60,
    })
}

fn screen_of(b: &Arc<Script>) -> Screen {
    let backend: Arc<dyn Backend> = b.clone();
    Screen::new(backend, Arc::new(AllowAll)).with_settle(Duration::ZERO)
}

// FR-scr-5
#[tokio::test]
async fn what_moved_while_the_elements_were_read_is_read_again() {
    // the dialog comes up while the first read is under way: the quick picture after it differs, so it is read again
    let b = Script::new(vec![plain(), dialog()], vec![dialog()]);
    let shot = screen_of(&b)
        .settled()
        .await
        .unwrap_or_else(|e| unreachable!("{e}"));
    assert_eq!(b.reads(), 2);
    assert_eq!(shot.frame, dialog());
}

// FR-scr-5
#[tokio::test]
async fn a_blinking_cursor_while_the_elements_are_read_does_not_read_them_again() {
    let b = Script::new(vec![plain()], vec![caret()]);
    screen_of(&b)
        .settled()
        .await
        .unwrap_or_else(|e| unreachable!("{e}"));
    assert_eq!(b.reads(), 1);
}

// FR-scr-12
#[tokio::test]
async fn the_last_look_is_kept_only_while_the_screen_is_the_one_it_was_made_of() {
    let b = Script::new(vec![plain(), dialog()], vec![plain(), caret(), dialog()]);
    let s = screen_of(&b);
    s.shot().await.unwrap_or_else(|e| unreachable!("{e}"));
    assert_eq!(b.reads(), 1);
    // only the cursor blinked: the elements of that look are still the ones there
    s.shot().await.unwrap_or_else(|e| unreachable!("{e}"));
    assert_eq!(b.reads(), 1);
    // a dialog came: what was numbered before is read again, so an old number cannot land on what is there now
    let now = s.shot().await.unwrap_or_else(|e| unreachable!("{e}"));
    assert_eq!(b.reads(), 2);
    assert_eq!(now.frame, dialog());
}
