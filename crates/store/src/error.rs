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
    /// A setting value was refused.
    #[error("{0}")]
    Setting(#[from] anybot_core::SettingError),
    /// The target does not fit the setting's scope.
    #[error("這個設定不能放在這裡：{0}")]
    BadTarget(String),
    /// Stored JSON could not be read or written.
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
    /// No such event, or it is not a setting change.
    #[error("找不到這筆設定變更：{0}")]
    NoSuchChange(u64),
    /// The master key exists but cannot be used, or cannot be stored. A new
    /// one is never made in its place.
    #[error("主金鑰有問題：{0}")]
    MasterKey(String),
    /// A stored secret does not decrypt with the master key.
    #[error("解不開已存的秘密 {0}")]
    SecretUnreadable(i64),
    /// A secret was refused; the text says why and never contains a value.
    #[error("{0}")]
    BadSecret(String),
    /// The secret is still used by something and cannot be deleted.
    #[error("{0}")]
    SecretInUse(String),
    /// No such secret.
    #[error("找不到這筆秘密")]
    NoSuchSecret(i64),
    /// Another Bot that is not deleted already has this name.
    #[error("已經有叫 {0} 的 Bot")]
    BotNameTaken(String),
    /// No such Bot.
    #[error("找不到這個 Bot")]
    NoSuchBot(i64),
    /// More than one main model and three fallbacks.
    #[error("最多一個主要模型加三個備援")]
    TooManyModels,
    /// A model refers to a service that does not exist.
    #[error("找不到服務 {0}")]
    NoSuchProvider(i64),
    /// Bots still use this service, so it cannot be deleted.
    #[error("這些 Bot 還在用這個服務：{}。先幫它們換模型", .0.join("、"))]
    ProviderInUse(Vec<String>),
    /// A custom thread title is too long or has several lines.
    #[error("標題最多 40 個字，不能換行")]
    BadTitle,
    /// A rail section name is empty or longer than 20 characters.
    #[error("分區名稱要 1 到 20 個字")]
    BadGroupName,
    /// Another rail section already has this name.
    #[error("已經有叫這個名字的分區")]
    GroupNameTaken,
    /// No such rail section.
    #[error("找不到這個分區")]
    NoSuchGroup(i64),
    /// A group chat needs at least two Bots to start with.
    #[error("至少要有 2 個 Bot 才能建群組聊天")]
    GroupTooSmall,
    /// A group member is a group, deleted, unknown or listed twice.
    #[error("群組成員只能是沒刪掉的 Bot，而且不能重複")]
    BadMembers,
    /// A permission rule was refused; the text is a code the web translates.
    #[error("{0}")]
    BadRule(String),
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
