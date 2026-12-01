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
}

/// Result with the agent's error.
pub type Result<T> = std::result::Result<T, Error>;
