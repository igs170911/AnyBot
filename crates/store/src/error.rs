//! Errors of the storage layer.

use std::path::PathBuf;

fn msg(code: &str, params: &[(&str, &str)]) -> String {
    anybot_core::render(anybot_core::Lang::ZhTw, &format!("err.{code}"), params)
}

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
    /// An event does not match its registered format.
    #[error("{0}")]
    Event(#[from] anybot_core::EventError),
    /// A setting value was refused.
    #[error("{0}")]
    Setting(#[from] anybot_core::SettingError),
    /// The target does not fit the setting's scope.
    #[error("{}", msg("bad_target", &[("detail", .0)]))]
    BadTarget(String),
    /// An attachment id is empty or not hexadecimal.
    #[error("bad attachment id")]
    BadAttachment,
    /// Stored JSON could not be read or written.
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
    /// No such event, or it is not a setting change.
    #[error("{}", msg("no_such_change", &[("id", &.0.to_string())]))]
    NoSuchChange(u64),
    /// The master key exists but cannot be used, or cannot be stored. A new
    /// one is never made in its place.
    #[error("{}", anybot_core::flat(.0))]
    MasterKey(String),
    /// A stored secret does not decrypt with the master key.
    #[error("{}", msg("secret_unreadable", &[("id", &.0.to_string())]))]
    SecretUnreadable(i64),
    /// A secret was refused; the text is a coded string (`anybot_core::coded`)
    /// that says why and never contains a value.
    #[error("{}", anybot_core::flat(.0))]
    BadSecret(String),
    /// The secret is still used by something and cannot be deleted; coded string.
    #[error("{}", anybot_core::flat(.0))]
    SecretInUse(String),
    /// No such secret.
    #[error("{}", msg("not_found_secret", &[]))]
    NoSuchSecret(i64),
    /// Another Bot that is not deleted already has this name.
    #[error("{}", msg("bot_name_taken", &[("name", .0)]))]
    BotNameTaken(String),
    /// A Bot's name, description, instructions or model entry is out of range;
    /// the code is the `err.<code>` to show.
    #[error("{}", msg(.0, &[]))]
    BadBotText(&'static str),
    /// A `.anybot` file is of another version or is broken; a code the web translates.
    #[error("{}", msg(.0, &[]))]
    BadPack(&'static str),
    /// A file given to restore from is not a backup this version can use; a code the web translates.
    #[error("{}", msg(.0, &[]))]
    BadBackup(&'static str),
    /// No such Bot.
    #[error("{}", msg("not_found_bot", &[]))]
    NoSuchBot(i64),
    /// More than one main model and three fallbacks.
    #[error("{}", msg("too_many_models", &[]))]
    TooManyModels,
    /// A model refers to a service that does not exist.
    #[error("{}", msg("no_such_provider", &[("id", &.0.to_string())]))]
    NoSuchProvider(i64),
    /// Bots still use this service, so it cannot be deleted.
    #[error("{}", msg("provider_in_use", &[("bots", &.0.join("、"))]))]
    ProviderInUse(Vec<String>),
    /// Another MCP server already has this name.
    #[error("{}", msg("mcp_name_taken", &[("name", .0)]))]
    McpNameTaken(String),
    /// A custom thread title is too long or has several lines.
    #[error("{}", msg("bad_title", &[]))]
    BadTitle,
    /// A rail section name is empty or longer than 20 characters.
    #[error("{}", msg("bad_group_name", &[]))]
    BadGroupName,
    /// Another rail section already has this name.
    #[error("{}", msg("group_name_taken", &[]))]
    GroupNameTaken,
    /// No such rail section.
    #[error("{}", msg("not_found_group", &[]))]
    NoSuchGroup(i64),
    /// A group chat needs at least two Bots to start with.
    #[error("{}", msg("group_too_small", &[]))]
    GroupTooSmall,
    /// A group member is a group, deleted, unknown or listed twice.
    #[error("{}", msg("bad_members", &[]))]
    BadMembers,
    /// A permission rule was refused; the text is a code the web translates.
    #[error("{0}")]
    BadRule(String),
    /// A skill was refused; a coded string (`anybot_core::coded`) that says why.
    #[error("{}", anybot_core::flat(.0))]
    Skill(String),
    /// A write was refused for lack of disk space (wiki 11); nothing is written until it works again.
    #[error("{}", msg("disk_full", &[]))]
    DiskFull,
    /// The writer thread is gone.
    #[error("writer thread is not running")]
    WriterGone,
}

/// Result alias of the store.
pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    /// A refused secret: `code` and `params` are what the web translates.
    pub(crate) fn bad_secret(code: &str, params: &[(&str, &str)]) -> Self {
        Self::BadSecret(anybot_core::coded(code, params))
    }

    /// A refused skill: `code` and `params` are what the web translates.
    pub fn skill(code: &str, params: &[(&str, &str)]) -> Self {
        Self::Skill(anybot_core::coded(code, params))
    }

    /// A master key problem: `code` and `params` are what the web translates.
    pub(crate) fn master_key(code: &str, params: &[(&str, &str)]) -> Self {
        Self::MasterKey(anybot_core::coded(code, params))
    }

    pub(crate) fn io(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        Self::Io {
            path: path.into(),
            source,
        }
    }
}

#[cfg(test)]
#[path = "error_tests.rs"]
mod tests;
