//! The screen tool (#126, wiki 84): `computer` looks at a machine's screen and
//! drives its mouse and keyboard. What sees and drives the screen is hidden
//! behind [`Backend`] (NFR-scr-5, NFR-scr-7), so the tool, the numbers of the
//! elements, the covering of card numbers and the permission rules do not
//! change with it; the fake screen of the tests is one backend (NFR-scr-6).

mod act;
mod backend;
mod batch;
mod frame;
mod live;
mod prepared;
mod provision;
mod redact;
mod report;
mod screen;
mod table;
#[cfg(any(test, feature = "test-support"))]
pub mod test_support;
mod tool;
mod words;

pub use backend::{Act, App, Backend, Element, Error, NotReady, Rect, Result, Shot, Status};
pub use batch::switches_programs;
pub use frame::Frame;
pub use live::{LIVE_EDGE, Picture, input_act, picture};
pub use prepared::{Opener, Prepared};
pub use provision::{Entry, Manifest, Provision, pinned};
pub use screen::Screen;
pub use table::MAX_ELEMENTS;
pub use tool::{ACTIONS, schema};
pub use words::{given_back, in_use, stopped};
