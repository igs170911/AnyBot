//! `anybot reset-password` (FR-set-2, 16 「忘記密碼」): a new password set on
//! the host itself, and every device logged out.

use anybot_store::{Db, NewEvent};
use serde_json::json;

use super::password::{MIN_PASSWORD_CHARS, hash_password};

/// Why a reset did not happen (the command line says it in English).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResetError {
    /// Shorter than [`MIN_PASSWORD_CHARS`].
    TooShort(usize),
    /// The database refused.
    Store(String),
}

impl std::fmt::Display for ResetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooShort(n) => write!(f, "the password must have at least {n} characters"),
            Self::Store(e) => write!(f, "cannot save the password: {e}"),
        }
    }
}

/// Set `password` as AnyBot's password and log every device out; how many
/// were logged in. AnyBot must not be running (the caller holds the folder's lock).
pub async fn reset_password(db: &Db, password: &str) -> Result<usize, ResetError> {
    if password.chars().count() < MIN_PASSWORD_CHARS {
        return Err(ResetError::TooShort(MIN_PASSWORD_CHARS));
    }
    let owned = password.to_owned();
    let hash = tokio::task::spawn_blocking(move || hash_password(&owned))
        .await
        .ok()
        .flatten()
        .ok_or_else(|| ResetError::Store("hashing failed".into()))?;
    let store = |e: anybot_store::Error| ResetError::Store(e.to_string());
    db.replace_password_hash(hash).await.map_err(store)?;
    let out = db.revoke_all_devices().await.map_err(store)?;
    let body = json!({ "devices_logged_out": out, "where": "host" });
    let e = NewEvent::new("auth.password_reset", "you", body.to_string());
    db.append(e).await.map_err(store)?;
    Ok(out)
}
