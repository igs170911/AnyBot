//! The browser tools (#119, wiki 83): Chromium driven over a minimal DevTools
//! client, per-Bot profiles, and `web_fetch`. Outbound connections are allowed
//! here (DevTools on this machine, public web pages); nothing here listens.

mod act;
#[cfg(test)]
mod bug_props_tests;
mod cdp;
mod chrome;
mod error;
mod fetch;
mod find;
mod follow;
mod guard;
mod html;
mod input;
mod instance;
mod launch;
mod live;
mod page;
mod pool;
mod provide;
mod read;
mod review;
mod search;
mod send;
mod shot;
mod snap;
mod spot;
mod sys;
mod tool;
mod ua;
mod words;

pub use cdp::{Cdp, Event};
pub use chrome::{Pin, pin_for};
pub use error::{Error, Result};
pub use fetch::{Unread, WebFetch};
pub use find::find_browser;
pub use follow::LiveEvent;
pub use guard::hard_block;
pub use input::send_input;
pub use instance::{Instance, Tab};
pub use launch::{Display, HeadlessWhy, StartBlocked};
pub use live::{Frame, Screencast};
pub use page::{Caller, DialogInfo, Page, PageState};
pub use pool::{Browser, Owner, TabView};
pub use read::{MAX_ELEMENTS, MAX_TEXT, Mode, render as render_read};
pub use review::ModelPostCheck;
pub use shot::png_size;
pub use tool::{ACTIONS, schema as tool_schema};
