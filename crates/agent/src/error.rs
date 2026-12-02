//! Errors of the agent.

/// What can go wrong when working with a thread.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The database failed.
    #[error(transparent)]
    Store(#[from] anybot_store::Error),
    /// No such thread, Bot or queued message.
    #[error("not found")]
    NotFound,
    /// The thread is running or waiting, so this cannot be done now.
    #[error("the thread is busy")]
    Busy,
    /// The input was refused; `code` is what the web translates (`err.<code>`).
    #[error("{code}")]
    Invalid {
        /// Stable code of the refusal.
        code: &'static str,
        /// Values filled into the text.
        params: Vec<(String, String)>,
    },
}

impl Error {
    /// A refusal with a code and no parameters.
    pub fn invalid(code: &'static str) -> Self {
        Self::Invalid {
            code,
            params: Vec::new(),
        }
    }

    /// A refusal with a code and parameters.
    pub fn invalid_with(code: &'static str, params: &[(&str, &str)]) -> Self {
        Self::Invalid {
            code,
            params: params
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
        }
    }
}

/// Result with the agent's error.
pub type Result<T> = std::result::Result<T, Error>;
