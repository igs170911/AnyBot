//! The seam to whatever sees and drives the screen (NFR-scr-5, NFR-scr-7): the
//! tool and the permission rules only ever talk to a [`Backend`].

use std::time::Duration;

use anybot_tools::BoxFuture;
use serde_json::Value;

use crate::frame::Frame;
use crate::input::{Button, Turn};
use crate::shoot::Raw;

/// A rectangle on the screen, in the screen's own pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    /// Whether the point is inside.
    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }

    /// Pixels covered.
    pub fn area(&self) -> i64 {
        i64::from(self.w.max(0)) * i64::from(self.h.max(0))
    }

    /// The middle.
    pub fn center(&self) -> (i32, i32) {
        (self.x + self.w / 2, self.y + self.h / 2)
    }

    /// The part of this inside `outer`, if any.
    pub fn within(&self, outer: &Rect) -> Option<Rect> {
        let (x, y) = (self.x.max(outer.x), self.y.max(outer.y));
        let right = (self.x + self.w).min(outer.x + outer.w);
        let bottom = (self.y + self.h).min(outer.y + outer.h);
        (right > x && bottom > y).then_some(Rect {
            x,
            y,
            w: right - x,
            h: bottom - y,
        })
    }
}

/// The program in front and the title of its window.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct App {
    /// The program's name, the one the rules know it by.
    pub program: String,
    /// The window title (it changes all the time; only the AnyBot rule reads it).
    pub title: String,
}

/// One open window on the screen, for telling the model what else is open.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WindowInfo {
    pub app: String,
    pub title: String,
    pub active: bool,
    /// Which window it is, to bring that one to the front ([`Backend::raise`]).
    pub pid: i64,
    pub id: i64,
    /// Put away (minimized): it is open but nothing of it is on the screen.
    pub away: bool,
}

/// An element of the window in front that is scrolled out of sight: where it would be, in screen pixels.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Beyond {
    pub name: String,
    pub rect: Rect,
    /// The window it is in.
    pub window: Rect,
}

/// Something on the screen the user could press or fill in.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Element {
    /// Stays the same for as long as it is the same element, so its number does.
    pub key: String,
    /// `button`, `link`, `text field`, `menu item`…
    pub role: String,
    /// The text on it.
    pub name: String,
    /// What a field holds, when it can be read; a long text only as its start and its end.
    pub value: String,
    /// The text itself where `value` is shortened or has a number covered; empty when `value` is all there is
    /// ([`Element::text`]). Only compared with what the Bot typed: never shown, as a number in it may be a card's.
    pub whole: String,
    /// Where it is.
    pub rect: Rect,
    /// The program it belongs to.
    pub app: String,
    /// Relevant accessibility states (`focused`, `checked`, `selected`, `expanded`).
    pub states: Vec<String>,
}

impl Element {
    /// Everything the field holds.
    pub fn text(&self) -> &str {
        if self.whole.is_empty() {
            &self.value
        } else {
            &self.whole
        }
    }
}

/// What the screen looks like at one moment, in its own pixels.
#[derive(Debug, Clone)]
pub struct Shot {
    /// The picture.
    pub frame: Frame,
    /// What can be operated, in the order to number them.
    pub elements: Vec<Element>,
    /// The program in front.
    pub front: App,
}

/// One thing to do to the screen, in its own pixels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Act {
    Click {
        at: (i32, i32),
        /// The element it lands on, for a driver that can press it without the pointer.
        element: Option<Element>,
        right: bool,
        double: bool,
        mods: Vec<String>,
    },
    Type {
        text: String,
        /// The field to click first.
        into: Option<Element>,
        /// Select what the field holds first, so the text replaces it (OLD AnyBot's one-line fields, #585).
        replace: bool,
    },
    Key {
        combo: String,
    },
    Scroll {
        at: (i32, i32),
        /// Lines; negative is up.
        lines: i32,
    },
    ScrollHorizontal {
        at: (i32, i32),
        /// Lines; negative is left, positive is right.
        lines: i32,
    },
    Drag {
        from: (i32, i32),
        to: (i32, i32),
    },
    /// The pointer goes there (the person's hand in the live view; with a button held, it drags).
    Move {
        at: (i32, i32),
    },
    /// A button goes down or comes up there, with the modifier keys held (the person's hand in the live view).
    Press {
        at: (i32, i32),
        button: Button,
        down: bool,
        mods: Vec<String>,
    },
    /// The person's wheel or touchpad in the live view.
    Wheel {
        at: (i32, i32),
        turn: Turn,
        mods: Vec<String>,
    },
    /// A key (`ctrl`, `ArrowLeft`) goes down and stays down, or comes up; only one [`Backend::holds`] says yes to.
    Hold {
        key: String,
        down: bool,
    },
    /// The desktop's own input method is switched to its next one (between 中文 and English).
    NextInputMethod,
    OpenApp {
        name: String,
        /// A file for the program to open, as an absolute path.
        file: Option<String>,
        /// A browser opens it in a window of its own, not as a tab of the window that is there.
        new_window: bool,
        /// The profile of the browser it goes into, by its name; the browser's own choice when it has none of that name.
        profile: Option<String>,
    },
}

/// Why the screen cannot be used now, as a code the web translates and the words the model reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotReady {
    /// `no_driver`, `no_desktop`, `download_failed`, `permission`, `no_background`…
    pub code: String,
    /// What the code's sentence mentions.
    pub params: Value,
}

impl NotReady {
    /// A reason with no parameters.
    pub fn new(code: &str) -> Self {
        Self::with(code, Value::Null)
    }

    /// A reason with parameters.
    pub fn with(code: &str, params: Value) -> Self {
        Self {
            code: code.to_owned(),
            params,
        }
    }
}

/// Whether the screen can be used now (FR-scr-24).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    Ready,
    NotReady(NotReady),
}

/// What went wrong with one request to the backend.
#[derive(Debug, thiserror::Error, Clone, PartialEq, Eq)]
pub enum Error {
    #[error("the screen is not ready: {}", .0.code)]
    NotReady(NotReady),
    #[error("{0}")]
    Failed(String),
    /// The desktop it was connected to is not there any more (it was restarted, the person logged out): what holds
    /// this backend opens it again.
    #[error("{0}")]
    Gone(String),
}

/// What the backend gives back.
pub type Result<T> = std::result::Result<T, Error>;

/// Sees and drives one screen. A different backend (the driver AnyBot brings,
/// or the fake one of the tests) changes nothing above this trait.
pub trait Backend: Send + Sync {
    /// Whether it works now (checked before every action).
    fn status(&self) -> BoxFuture<'_, Status>;
    /// The picture and the elements, as they are now.
    fn shot(&self) -> BoxFuture<'_, Result<Shot>>;
    /// The same, with `frame` (a quick picture of [`Backend::live`] taken a moment ago) as the picture when the backend
    /// reads its elements apart from its pixels, so the screen is not copied twice in a row (#538).
    fn shot_of(&self, frame: Frame) -> BoxFuture<'_, Result<Shot>> {
        let _ = frame;
        self.shot()
    }
    /// The program in front now, without a picture.
    fn front(&self) -> BoxFuture<'_, Result<App>>;
    /// Where the window of `front` is on the screen, when this desktop can say (a wheel with no target turns over the
    /// middle of it, not over a bigger window of another program behind it that shows beside it).
    fn front_rect(&self, _front: &App) -> BoxFuture<'_, Option<Rect>> {
        Box::pin(async { None })
    }
    /// Do one thing.
    fn act(&self, act: Act) -> BoxFuture<'_, Result<()>>;
    /// The text on the clipboard, when this desktop can tell: what a Bot's `ctrl+v` just pasted (INV-post-2).
    fn copied(&self) -> BoxFuture<'_, Option<String>> {
        Box::pin(async { None })
    }
    /// Where the pointer is now, in screen pixels, when this desktop can tell (the
    /// report names it); `None` when it cannot.
    fn cursor(&self) -> Option<(i32, i32)> {
        None
    }
    /// When a person last used this desktop's mouse or keyboard, when it can tell that from the Bot's own input
    /// (INV-screen-6); `None`: it cannot, and the Bot does not give way.
    fn user_activity(&self) -> Option<std::sync::Arc<crate::user::Activity>> {
        None
    }
    /// Do one thing the person did in the live view. The person's own hand is not "someone else moving the
    /// mouse", so a backend that waits for a moving pointer (FR-scr-17) does not wait for this.
    fn act_by_person(&self, act: Act) -> BoxFuture<'_, Result<()>> {
        self.act(act)
    }
    /// Whether a key can be held down here ([`Act::Hold`]); where it cannot it is pressed and let go at once.
    fn holds(&self, _key: &str) -> bool {
        false
    }
    /// The picture for the live view (FR-scr-14): only the pixels, without reading the elements.
    fn live(&self) -> BoxFuture<'_, Result<Frame>> {
        Box::pin(async move { self.shot().await.map(|s| s.frame) })
    }
    /// The screen for the live video, as [`crate::Shoot::look`] gives it (in its own size, which a scaled desktop has
    /// more of than [`Backend::live`] shows).
    fn look(&self, _wait: Duration) -> BoxFuture<'_, Result<Option<Raw>>> {
        Box::pin(async move { self.live().await.map(|f| Some(f.into())) })
    }
    /// Somebody starts looking at the screen: one that sleeps is switched on, where this desktop lets that be done.
    fn wake(&self) {}
    /// The size of [`Backend::live`]'s picture when it is known without taking one (the person's input is placed
    /// by it, so a click does not wait for a picture).
    fn live_size(&self) -> BoxFuture<'_, Option<(u32, u32)>> {
        Box::pin(async { None })
    }
    /// The elements whose text holds `name` in the window in front, looked for through its whole tree: a look walks only
    /// the start of a big page's tree, and 12-12 Gmail's labels used it up before the composer's 「Send」 at its end.
    /// Nothing where a look already holds every element.
    fn find(&self, _name: &str) -> BoxFuture<'_, Vec<Element>> {
        Box::pin(async { Vec::new() })
    }
    /// Whether what tells the elements of windows (the desktop's accessibility service) is not there, so that nothing
    /// can be read of any window, whatever it shows.
    fn unreadable(&self) -> BoxFuture<'_, bool> {
        Box::pin(async { false })
    }
    /// What is known without trying anything (nothing is downloaded to find out), for the page that lists machines.
    fn peek(&self) -> BoxFuture<'_, Status> {
        self.status()
    }
    /// What is known, for somebody who is looking at the screen now: a desktop that went away, or was not there yet,
    /// is looked for again. Never asks the person anything (a permission waits for [`Backend::recheck`]).
    fn revive(&self) -> BoxFuture<'_, Status> {
        self.peek()
    }
    /// The person asked for this to be set up again: an answer of theirs that let us do only a part is not kept.
    fn ask_anew(&self) {}
    /// Check again whether it works, trying to get ready first (a download, a permission).
    fn recheck(&self) -> BoxFuture<'_, Status> {
        self.status()
    }
    /// Open windows (active window first, those put away last), when the backend can list them.
    fn windows(&self) -> BoxFuture<'_, Vec<WindowInfo>> {
        Box::pin(async { Vec::new() })
    }
    /// Bring an open window of [`Backend::windows`] to the front; `false` when this desktop cannot.
    fn raise(&self, _window: &WindowInfo) -> BoxFuture<'_, Result<bool>> {
        Box::pin(async { Ok(false) })
    }
    /// Ask an open window of [`Backend::windows`] to close, as its × does, wherever it is; `false` when this desktop
    /// has no way to but its keys.
    fn close(&self, _window: &WindowInfo) -> BoxFuture<'_, Result<bool>> {
        Box::pin(async { Ok(false) })
    }
    /// The elements whose text holds `name` in the window in front that are above or below what shows of it, when the
    /// desktop tells of them: scrolling brings them there.
    fn beyond(&self, _name: &str) -> BoxFuture<'_, Vec<Beyond>> {
        Box::pin(async { Vec::new() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_point_is_inside_a_rectangle_by_its_top_left_edge() {
        let r = Rect {
            x: 10,
            y: 20,
            w: 30,
            h: 40,
        };
        assert!(r.contains(10, 20) && r.contains(39, 59));
        assert!(!r.contains(40, 20) && !r.contains(10, 60) && !r.contains(9, 20));
        assert_eq!(r.center(), (25, 40));
        assert_eq!(r.area(), 1200);
        assert_eq!(Rect::default().area(), 0);
    }

    /// A backend that only does what it must.
    struct Bare(std::sync::Mutex<Vec<Act>>);

    impl Backend for Bare {
        fn status(&self) -> BoxFuture<'_, Status> {
            Box::pin(async { Status::NotReady(NotReady::new("no_driver")) })
        }
        fn shot(&self) -> BoxFuture<'_, Result<Shot>> {
            Box::pin(async {
                Ok(Shot {
                    frame: Frame::new(4, 2, [1, 2, 3, 255]),
                    elements: Vec::new(),
                    front: App::default(),
                })
            })
        }
        fn front(&self) -> BoxFuture<'_, Result<App>> {
            Box::pin(async { Ok(App::default()) })
        }
        fn act(&self, act: Act) -> BoxFuture<'_, Result<()>> {
            self.0.lock().unwrap().push(act);
            Box::pin(async { Ok(()) })
        }
    }

    #[tokio::test]
    async fn a_backend_that_adds_nothing_answers_with_what_it_has() {
        let b = Bare(std::sync::Mutex::new(Vec::new()));
        // the live picture is the look's, and a picture handed in is not used
        let live = b.live().await.unwrap();
        assert_eq!((live.w, live.h), (4, 2));
        let shot = b.shot_of(Frame::new(9, 9, [0; 4])).await.unwrap();
        assert_eq!((shot.frame.w, shot.frame.h), (4, 2));
        assert_eq!(b.live_size().await, None);
        assert_eq!(b.cursor(), None);
        assert_eq!(b.front().await, Ok(App::default()));
        // what the person does is done like anything else
        assert!(b.act_by_person(Act::Move { at: (3, 4) }).await.is_ok());
        assert_eq!(*b.0.lock().unwrap(), [Act::Move { at: (3, 4) }]);
        b.wake();
        // peeking and checking again are the plain status
        let status = b.status().await;
        assert_eq!(b.peek().await, status);
        assert_eq!(b.recheck().await, status);
        assert_eq!(b.revive().await, status);
        // the live video has the look's pixels
        let raw = b.look(Duration::ZERO).await.unwrap().unwrap();
        assert_eq!((raw.w, raw.h), (4, 2));
        // what this desktop cannot tell or do is said so: no windows, no one watched, no key kept down
        let front = App::default();
        assert_eq!(b.front_rect(&front).await, None);
        assert!(b.user_activity().is_none());
        assert!(!b.holds("shift"));
        assert!(b.windows().await.is_empty());
        assert_eq!(b.raise(&WindowInfo::default()).await, Ok(false));
        assert_eq!(b.close(&WindowInfo::default()).await, Ok(false));
        assert!(b.find("Send").await.is_empty());
        assert!(!b.unreadable().await);
        assert!(b.beyond("Send").await.is_empty());
    }
}
