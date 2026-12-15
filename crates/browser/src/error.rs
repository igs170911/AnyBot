//! The errors of the browser crate; the words the model reads are in `words.rs`.

/// What can go wrong between AnyBot and the browser.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// No Chromium-family browser is installed on this machine.
    #[error("no Chrome or Chromium found on this machine")]
    NoBrowser,
    /// The browser did not start or did not say where it listens.
    #[error("the browser did not start: {0}")]
    Launch(String),
    /// The system forbids a browser it has no profile for (one AnyBot downloaded) to open its sandbox.
    #[error("the system does not let a downloaded browser open its sandbox")]
    UsernsBlocked,
    /// The DevTools connection failed or was refused.
    #[error("devtools: {0}")]
    Cdp(String),
    /// The browser went away while a command was waiting.
    #[error("the browser closed")]
    Closed,
    /// A command did not answer in time.
    #[error("timed out waiting for {0}")]
    Timeout(String),
    /// The page has a JavaScript dialog open that must be answered first.
    #[error("the page has a dialog open")]
    Dialog,
    /// No element on the page has this number (or this text); true when it was a number.
    #[error("no element {0}")]
    NoElement(String, bool),
    /// There is no open tab in this turn.
    #[error("no tab is open")]
    NoTab,
    /// The turn has no tab with this number.
    #[error("no tab {0}")]
    NoSuchTab(u64),
    /// The profile is not one given to this Bot.
    #[error("profile {0} is not given to this Bot")]
    NotAssigned(String),
    /// A navigation was refused by the guard; the reasons are on the page.
    #[error("navigation blocked")]
    Blocked,
    /// The address the person typed was not opened; the reason as a code for the page (`@i18n:…`).
    #[error("{0}")]
    Refused(String),
    /// Safari does not allow remote automation yet (the person turns it on once, in Safari).
    #[error("Safari does not allow remote automation")]
    SafariOff,
    /// The database failed.
    #[error("database: {0}")]
    Store(String),
    /// Anything else, with the reason.
    #[error("{0}")]
    Other(String),
}

/// A result of this crate.
pub type Result<T> = std::result::Result<T, Error>;
