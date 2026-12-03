//! The browser tools (#119, wiki 83): Chromium driven over a minimal DevTools
//! client, per-Bot profiles, and `web_fetch`. Outbound connections are allowed
//! here (DevTools on this machine, public web pages); nothing here listens.

mod cdp;
mod error;
mod find;
mod instance;
mod launch;

pub use cdp::{Cdp, Event};
pub use error::{Error, Result};
pub use find::{find_browser, find_in};
pub use instance::{Instance, Tab};
