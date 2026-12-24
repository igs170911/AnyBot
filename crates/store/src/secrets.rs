//! Secrets such as service keys: each one sealed with AES-256-GCM under a master key.
//!
//! The row id is part of the authenticated data, so a ciphertext copied into
//! another row does not open. The row is inserted first to learn its id, then
//! sealed, all inside one write. Plaintext only leaves through
//! [`Vault::reveal_for_request`], for the code that is about to send it.

mod checks;
mod fill;
mod key_source;
mod kinds;
mod placeholder;
mod records;
mod recovery;
mod redact;
mod sign_in;
mod structured;
mod totp;
mod words;

#[cfg(test)]
mod records_tests;
#[cfg(test)]
mod structured_tests;
#[cfg(test)]
mod tests;

use std::path::Path;
use std::sync::Arc;

use aes_gcm::aead::{Aead, AeadCore, KeyInit, OsRng, Payload};
use aes_gcm::{Aes256Gcm, Key as AesKey, Nonce};
use rusqlite::{Connection, OptionalExtension, params};
use tokio::sync::Mutex;

use crate::Db;
use crate::error::{Error, Result};
use crate::settings::now_ms;
pub use fill::Fill;
pub use key_source::{FileSource, Key, KeySource, Standard};
pub use kinds::MAX_SITES;
pub use placeholder::{CommandKeyHint, Resolved};
pub use records::{Kind, LastUse, NewSecret, SecretInfo, SecretPatch, Use};
pub use recovery::{KeyState, backup_key};
pub use redact::Redactor;
pub use structured::{Revealed, check_fields};

const NONCE_LEN: usize = 12;

fn aad(id: i64) -> Vec<u8> {
    format!("anybot-secret-v1:{id}").into_bytes()
}

fn seal(key: &Key, id: i64, plaintext: &str) -> Result<(Vec<u8>, Vec<u8>)> {
    let cipher = Aes256Gcm::new(AesKey::<Aes256Gcm>::from_slice(key));
    let nonce = Aes256Gcm::generate_nonce(&mut OsRng);
    let aad = aad(id);
    let payload = Payload {
        msg: plaintext.as_bytes(),
        aad: &aad,
    };
    let ct = cipher
        .encrypt(&nonce, payload)
        .map_err(|_| Error::master_key("master_key_encrypt", &[]))?;
    Ok((nonce.to_vec(), ct))
}

fn open(key: &Key, id: i64, nonce: &[u8], ciphertext: &[u8]) -> Result<String> {
    if nonce.len() != NONCE_LEN {
        return Err(Error::SecretUnreadable(id));
    }
    let cipher = Aes256Gcm::new(AesKey::<Aes256Gcm>::from_slice(key));
    let aad = aad(id);
    let payload = Payload {
        msg: ciphertext,
        aad: &aad,
    };
    let plain = cipher
        .decrypt(Nonce::from_slice(nonce), payload)
        .map_err(|_| Error::SecretUnreadable(id))?;
    String::from_utf8(plain).map_err(|_| Error::SecretUnreadable(id))
}

/// Seals and opens secrets in a [`Db`]. Cheap to clone; the master key is
/// fetched on first use and then kept in memory.
#[derive(Clone)]
pub struct Vault {
    source: Arc<dyn KeySource>,
    key: Arc<Mutex<Option<Key>>>,
    redactor: Arc<Mutex<Option<Arc<Redactor>>>>,
}

impl std::fmt::Debug for Vault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Vault").finish_non_exhaustive()
    }
}

impl Vault {
    /// A vault whose master key comes from `source`.
    pub fn new(source: Arc<dyn KeySource>) -> Self {
        Self {
            source,
            key: Arc::new(Mutex::new(None)),
            redactor: Arc::new(Mutex::new(None)),
        }
    }

    /// The usual vault for a data directory: keyring, else `master.key`.
    pub fn for_data_dir(data_dir: &Path) -> Self {
        Self::new(Arc::new(Standard::new(data_dir)))
    }

    /// The master key. With `create`, a missing key is made, but only if no
    /// secret is stored yet: otherwise the old key was lost, and a new one
    /// would silently orphan everything.
    pub(super) async fn master(&self, db: &Db, create: bool) -> Result<Key> {
        let mut slot = self.key.lock().await;
        if let Some(k) = *slot {
            return Ok(k);
        }
        let source = self.source.clone();
        let found = tokio::task::spawn_blocking(move || source.read())
            .await
            .map_err(|_| Error::WriterGone)??;
        let key = match found {
            Some(k) => k,
            None => {
                let stored = db.read(count).await?;
                if !create || stored > 0 {
                    let code = if stored > 0 {
                        "master_key_lost"
                    } else {
                        "master_key_none"
                    };
                    return Err(Error::master_key(code, &[]));
                }
                let fresh = Aes256Gcm::generate_key(OsRng);
                let mut k = [0u8; key_source::KEY_LEN];
                k.copy_from_slice(&fresh);
                let source = self.source.clone();
                tokio::task::spawn_blocking(move || source.create(&k))
                    .await
                    .map_err(|_| Error::WriterGone)??;
                k
            }
        };
        *slot = Some(key);
        Ok(key)
    }

    /// Store a service key for provider `provider_id`, replacing the old one.
    /// The secret and the provider's pointer to it change in one write.
    pub async fn set_provider_key(
        &self,
        db: &Db,
        provider_id: i64,
        name: &str,
        plaintext: &str,
    ) -> Result<bool> {
        let key = self.master(db, true).await?;
        let (name, plaintext) = (name.to_owned(), plaintext.to_owned());
        let out = db.write(move |conn| {
            let tx = conn.transaction()?;
            let current: Option<Option<i64>> = tx
                .query_row(
                    "SELECT key_secret_id FROM providers WHERE id = ?1",
                    [provider_id],
                    |r| r.get(0),
                )
                .optional()?;
            let Some(current) = current else {
                return Ok(false);
            };
            match current {
                Some(id) => {
                    let (nonce, ct) = seal(&key, id, &plaintext)?;
                    tx.execute(
                        "UPDATE secrets SET name = ?1, nonce = ?2, ciphertext = ?3, updated_ms = ?4 WHERE id = ?5",
                        params![name, nonce, ct, now_ms(), id],
                    )?;
                }
                None => {
                    let id = insert_in(&tx, &key, &name, &plaintext)?;
                    tx.execute(
                        "UPDATE providers SET key_secret_id = ?1 WHERE id = ?2",
                        params![id, provider_id],
                    )?;
                }
            }
            tx.commit()?;
            Ok(true)
        })
        .await;
        self.forget_redactor().await;
        out
    }

    /// Store a standalone secret; returns its id.
    pub async fn put(&self, db: &Db, name: &str, plaintext: &str) -> Result<i64> {
        let key = self.master(db, true).await?;
        let (name, plaintext) = (name.to_owned(), plaintext.to_owned());
        let out = db
            .write(move |conn| {
                let tx = conn.transaction()?;
                let id = insert_in(&tx, &key, &name, &plaintext)?;
                tx.commit()?;
                Ok(id)
            })
            .await;
        self.forget_redactor().await;
        out
    }

    /// The plaintext of secret `id`. Only for the code that is about to put
    /// it into an outgoing request; never pass it on to the API or the log.
    pub async fn reveal_for_request(&self, db: &Db, id: i64) -> Result<Option<String>> {
        let key = self.master(db, false).await?;
        let row: Option<(Vec<u8>, Vec<u8>)> = db
            .read(move |c| {
                Ok(c.query_row(
                    "SELECT nonce, ciphertext FROM secrets WHERE id = ?1",
                    [id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?)
            })
            .await?;
        row.map(|(nonce, ct)| open(&key, id, &nonce, &ct))
            .transpose()
    }
}

fn count(conn: &Connection) -> Result<i64> {
    Ok(conn.query_row("SELECT COUNT(*) FROM secrets", [], |r| r.get(0))?)
}

fn insert_in(
    tx: &rusqlite::Transaction<'_>,
    key: &Key,
    name: &str,
    plaintext: &str,
) -> Result<i64> {
    let now = now_ms();
    tx.execute(
        "INSERT INTO secrets (kind, name, nonce, ciphertext, created_ms, updated_ms)
         VALUES ('service_key', ?1, x'', x'', ?2, ?2)",
        params![name, now],
    )?;
    let id = tx.last_insert_rowid();
    let (nonce, ct) = seal(key, id, plaintext)?;
    tx.execute(
        "UPDATE secrets SET nonce = ?1, ciphertext = ?2 WHERE id = ?3",
        params![nonce, ct, id],
    )?;
    Ok(id)
}

impl Db {
    /// Forget a provider's key: the secret is deleted and the pointer cleared.
    /// Returns false if the provider has no key (or does not exist).
    pub async fn clear_provider_key(&self, provider_id: i64) -> Result<bool> {
        self.write(move |conn| {
            let tx = conn.transaction()?;
            let id: Option<Option<i64>> = tx
                .query_row(
                    "SELECT key_secret_id FROM providers WHERE id = ?1",
                    [provider_id],
                    |r| r.get(0),
                )
                .optional()?;
            let Some(Some(id)) = id else {
                return Ok(false);
            };
            tx.execute(
                "UPDATE providers SET key_secret_id = NULL WHERE id = ?1",
                [provider_id],
            )?;
            tx.execute("DELETE FROM secrets WHERE id = ?1", [id])?;
            tx.commit()?;
            Ok(true)
        })
        .await
    }
}
