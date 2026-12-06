//! Recovery key: the master key written as 24 words, to show once and to restore from.

use bip39::{Language, Mnemonic};

use super::{Key, Vault, key_source::KEY_LEN, open};
use crate::error::{Error, Result};
use crate::{Candidate, Db};
use rusqlite::OptionalExtension;

const ACKED: &str = "recovery_acknowledged";

/// Can this machine open its secrets?
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyState {
    /// The master key is there (or nothing is stored yet, so none is needed).
    Ready,
    /// Secrets are stored but the master key is missing or unreadable; the
    /// text says why. Use the recovery key.
    Locked(String),
}

fn secret_id(e: &Error) -> String {
    match e {
        Error::SecretUnreadable(id) => id.to_string(),
        _ => String::new(),
    }
}

fn words_of(key: &Key) -> Result<String> {
    Mnemonic::from_entropy(key)
        .map(|m| m.to_string())
        .map_err(|e| Error::master_key("recovery_convert", &[("why", &e.to_string())]))
}

fn key_of(words: &str) -> Result<Key> {
    let bad = |why: String| Error::bad_secret("recovery_bad", &[("why", &why)]);
    let m = Mnemonic::parse_in_normalized(Language::English, &words.to_lowercase())
        .map_err(|e| bad(e.to_string()))?;
    let entropy = m.to_entropy();
    let mut key = [0u8; KEY_LEN];
    if entropy.len() != KEY_LEN {
        return Err(bad(anybot_core::coded("recovery_need_24", &[])));
    }
    key.copy_from_slice(&entropy);
    Ok(key)
}

impl Vault {
    /// Whether the master key works for this database.
    pub async fn key_state(&self, db: &Db) -> Result<KeyState> {
        match self.all_plain(db).await {
            Ok(_) => Ok(KeyState::Ready),
            Err(e @ (Error::MasterKey(_) | Error::SecretUnreadable(_))) => {
                Ok(KeyState::Locked(match e {
                    Error::MasterKey(coded) => coded,
                    other => anybot_core::coded("secret_unreadable", &[("id", &secret_id(&other))]),
                }))
            }
            Err(e) => Err(e),
        }
    }

    /// The 24 recovery words. Makes the master key first if this is a fresh
    /// install with no key and no secrets yet.
    pub async fn recovery_words(&self, db: &Db) -> Result<String> {
        let key = self.master(db, true).await?;
        words_of(&key)
    }

    /// Whether the user already saw the words at first setup.
    pub async fn recovery_acknowledged(&self, db: &Db) -> Result<bool> {
        let seen: Option<String> = db
            .read(|c| {
                Ok(c.query_row(
                    "SELECT value FROM secret_meta WHERE key = ?1",
                    [ACKED],
                    |r| r.get(0),
                )
                .optional()?)
            })
            .await?;
        Ok(seen.is_some())
    }

    /// Remember that the user confirmed they saved the words.
    pub async fn acknowledge_recovery(&self, db: &Db) -> Result<()> {
        db.write(|c| {
            c.execute(
                "INSERT OR REPLACE INTO secret_meta (key, value) VALUES (?1, '1')",
                [ACKED],
            )?;
            Ok(())
        })
        .await
    }

    /// Put the master key back from its 24 words. The key must open the
    /// secrets stored here, otherwise nothing changes.
    pub async fn restore_from_words(&self, db: &Db, words: &str) -> Result<()> {
        let key = key_of(words)?;
        let sample: Option<(i64, Vec<u8>, Vec<u8>)> = db
            .read(|c| {
                Ok(c.query_row(
                    "SELECT id, nonce, ciphertext FROM secrets ORDER BY id LIMIT 1",
                    [],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .optional()?)
            })
            .await?;
        if let Some((id, nonce, ct)) = sample
            && open(&key, id, &nonce, &ct).is_err()
        {
            return Err(Error::bad_secret("recovery_wrong_key", &[]));
        }
        let source = self.source.clone();
        tokio::task::spawn_blocking(move || source.replace(&key))
            .await
            .map_err(|_| Error::WriterGone)??;
        *self.key.lock().await = Some(key);
        self.forget_redactor().await;
        Ok(())
    }
}

impl Vault {
    /// Whether the master key here opens the secrets of the backup `c`
    /// (always, when it has none). Never makes a key.
    pub async fn opens_backup(&self, c: &Candidate) -> Result<bool> {
        let Some((id, nonce, ct)) = &c.sample else {
            return Ok(true);
        };
        let cached = *self.key.lock().await;
        let key = match cached {
            Some(k) => Some(k),
            None => {
                let source = self.source.clone();
                tokio::task::spawn_blocking(move || source.read())
                    .await
                    .map_err(|_| Error::WriterGone)?
                    .unwrap_or(None)
            }
        };
        Ok(key.is_some_and(|k| open(&k, *id, nonce, ct).is_ok()))
    }
}

/// The master key the 24 `words` stand for, if it opens the secrets of the
/// backup `c`; otherwise `recovery_wrong_key` and nothing changes.
pub fn backup_key(words: &str, c: &Candidate) -> Result<Key> {
    let key = key_of(words)?;
    if let Some((id, nonce, ct)) = &c.sample
        && open(&key, *id, nonce, ct).is_err()
    {
        return Err(Error::bad_secret("restore_wrong_key", &[]));
    }
    Ok(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_roundtrip() {
        let key = [7u8; KEY_LEN];
        let words = words_of(&key).unwrap();
        assert_eq!(words.split(' ').count(), 24);
        assert_eq!(key_of(&words).unwrap(), key);
        assert_eq!(
            key_of(&format!("  {}  ", words.to_uppercase().replace(' ', "  "))).unwrap(),
            key
        );
    }

    #[test]
    fn typo_is_refused() {
        let words = words_of(&[9u8; KEY_LEN]).unwrap();
        let mut w: Vec<&str> = words.split(' ').collect();
        w[3] = "zzzz";
        assert!(key_of(&w.join(" ")).is_err());
        assert!(key_of("abandon abandon").is_err());
    }
}
