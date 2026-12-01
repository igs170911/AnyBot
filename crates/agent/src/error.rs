//! Errors of the agent.

/// What can go wrong when working with a thread.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The database failed.
    #[error(transparent)]
    Store(#[from] anybot_store::Error),
    /// No such thread, Bot or queued message.
    #[error("找不到")]
    NotFound,
    /// The thread is running or waiting, so this cannot be done now.
    #[error("對話進行中，不能這樣做")]
    Busy,
    /// The input was refused; the text is meant for the user.
    #[error("{0}")]
    Invalid(String),
}

/// Result with the agent's error.
pub type Result<T> = std::result::Result<T, Error>;
