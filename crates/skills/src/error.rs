//! What can go wrong with a skill.

/// A skill was refused or could not be stored.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Refused; a coded string (`anybot_core::coded`) the web translates.
    #[error("{}", anybot_core::flat(.0))]
    Bad(String),
    /// The database failed.
    #[error("{0}")]
    Store(#[from] anybot_store::Error),
    /// The cache folder could not be written.
    #[error("skill cache {path}: {source}")]
    Io {
        /// What was being written.
        path: String,
        /// Underlying error.
        source: std::io::Error,
    },
}

impl Error {
    /// A refusal: `code` and `params` are what the web translates.
    pub fn bad(code: &str, params: &[(&str, &str)]) -> Self {
        Self::Bad(anybot_core::coded(code, params))
    }
}

/// Result of skill operations.
pub type Result<T> = std::result::Result<T, Error>;
