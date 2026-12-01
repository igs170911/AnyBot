//! Errors of the storage layer.

use std::path::PathBuf;

/// Everything that can go wrong in the store.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// SQLite reported an error.
    #[error("sqlite: {0}")]
    Sqlite(#[from] rusqlite::Error),
    /// A file system operation failed.
    #[error("io on {path}: {source}")]
    Io {
        /// File or directory involved.
        path: PathBuf,
        /// Underlying error.
        source: std::io::Error,
    },
    /// The database was written by a newer version of the program.
    #[error("database is at version {found}, this program only knows up to {known}")]
    TooNew {
        /// Version stored in the database.
        found: u32,
        /// Latest version this build knows.
        known: u32,
    },
    /// A migration failed; the database was restored from the backup.
    #[error("migration {name} failed and the database was restored: {source}")]
    Migration {
        /// Name of the failing migration.
        name: &'static str,
        /// Underlying error.
        source: rusqlite::Error,
    },
    /// A migration failed and the restore failed as well.
    #[error("migration {name} failed and restoring {backup} also failed: {restore}")]
    RestoreFailed {
        /// Name of the failing migration.
        name: &'static str,
        /// Backup file that should have been restored.
        backup: PathBuf,
        /// Error of the restore.
        restore: String,
    },
    /// The writer thread is gone.
    #[error("writer thread is not running")]
    WriterGone,
}

/// Result alias of the store.
pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    pub(crate) fn io(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        Self::Io {
            path: path.into(),
            source,
        }
    }
}
