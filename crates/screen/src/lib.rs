//! The screen tool (#126, wiki 84): `computer` looks at a machine's screen and
//! drives its mouse and keyboard. What sees and drives the screen is hidden
//! behind [`Backend`] (NFR-scr-5, NFR-scr-7), so the tool, the numbers of the
//! elements, the covering of card numbers and the permission rules do not
//! change with it; the fake screen of the tests is one backend (NFR-scr-6).

mod act;
mod apps;
#[cfg(target_os = "linux")]
mod atspi;
mod backend;
mod batch;
mod blind;
mod captcha;
mod careful;
mod clock;
mod cua;
mod desks;
mod desktop;
mod fill;
mod frame;
mod gather;
#[cfg(target_os = "linux")]
mod gnome;
#[cfg(test)]
mod guard_tests;
mod handover;
mod hold;
mod idle;
mod ime;
mod input;
pub mod keys;
mod live;
#[cfg(target_os = "linux")]
mod locate;
mod lookout;
pub mod mac_access;
#[cfg(target_os = "macos")]
mod mac_input;
#[cfg(any(target_os = "macos", test))]
mod mac_keys;
#[cfg(target_os = "macos")]
mod mac_shot;
mod marks;
mod menu;
mod native;
mod native_act;
mod native_paste;
mod observe;
mod outcome;
mod overlay;
mod own;
mod page_words;
mod pages;
mod person;
#[cfg(target_os = "linux")]
mod portal;
mod post_words;
mod posting;
mod prepared;
mod profiles;
mod provision;
mod redact;
mod report;
mod screen;
mod shoot;
mod spot;
mod stale;
mod table;
#[cfg(any(test, feature = "test-support"))]
pub mod test_support;
mod tool;
mod typed;
mod user;
mod values;
mod wait;
#[cfg(target_os = "linux")]
mod wlr;
#[cfg(target_os = "linux")]
mod wlr_shot;
mod words;
#[cfg(target_os = "linux")]
mod x11;
#[cfg(target_os = "linux")]
mod xauth;
#[cfg(target_os = "linux")]
mod xkb;
#[cfg(target_os = "linux")]
pub mod xvfb_desk;

pub use backend::{
    Act, App, Backend, Beyond, Element, Error, NotReady, Rect, Result, Shot, Status, WindowInfo,
};
pub use batch::switches_programs;
pub use clock::Timing;
pub use cua::{Cua, Out};
pub use desks::{Desk, DeskOpener, Desks, IDLE as DESK_IDLE};
pub use desktop::{native_here, native_with, opener};
pub use frame::Frame;
pub use input::{Button, Clipboard, Input, NOTCH, Turn};
pub use lookout::Lookout;
pub use native::Native;
pub use outcome::Outcome;
pub use person::Person;
pub use prepared::{Opener, Prepared};
pub use provision::{Entry, Manifest, Pack, Provision, pinned};
pub use redact::cover;
pub use screen::Screen;
pub use shoot::{Raw, Shoot, rgba_of};
pub use table::MAX_ELEMENTS;
pub use tool::{ACTIONS, schema};
pub use user::{Activity, Settle};
pub use words::{given_back, own_desk, queue_gave_up, queue_stopped, stopped};
