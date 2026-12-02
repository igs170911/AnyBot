//! Tests of sealing secrets and of finding the master key.

use std::sync::{Arc, Mutex};

use super::key_source::{FileSource, Key, KeySource};
use super::{Error, Result, Vault};
use crate::test_support::temp_dir;
use crate::{Db, NewProvider};

/// A key source that lives in memory and can be made to fail.
#[derive(Debug, Default)]
pub(super) struct Memory {
    pub(super) key: Mutex<Option<Key>>,
    pub(super) broken: bool,
}

impl KeySource for Memory {
    fn read(&self) -> Result<Option<Key>> {
        if self.broken {
            return Err(Error::MasterKey("壞了".to_owned()));
        }
        Ok(*self.key.lock().unwrap())
    }

    fn create(&self, key: &Key) -> Result<()> {
        *self.key.lock().unwrap() = Some(*key);
        Ok(())
    }
}

pub(super) const CANARY: &str = "sk-canary-0123456789";

// FR-sec-1
#[tokio::test]
async fn secret_roundtrip() {
    let dir = temp_dir("secret-roundtrip");
    let db = Db::open(&dir).unwrap();
    let vault = Vault::new(Arc::new(Memory::default()));
    let id = vault.put(&db, "a", CANARY).await.unwrap();
    assert_eq!(
        vault.reveal_for_request(&db, id).await.unwrap().as_deref(),
        Some(CANARY)
    );
    assert_eq!(vault.reveal_for_request(&db, id + 9).await.unwrap(), None);
    // The stored bytes are not the plaintext.
    let blob: Vec<u8> = db
        .read(move |c| {
            Ok(
                c.query_row("SELECT ciphertext FROM secrets WHERE id = ?1", [id], |r| {
                    r.get(0)
                })?,
            )
        })
        .await
        .unwrap();
    assert!(!String::from_utf8_lossy(&blob).contains("canary"));
    // A row copied under another id does not open (the id is authenticated).
    let id2 = vault.put(&db, "b", "other").await.unwrap();
    db.write(move |c| {
        c.execute(
            "UPDATE secrets SET nonce = (SELECT nonce FROM secrets WHERE id = ?1),
             ciphertext = (SELECT ciphertext FROM secrets WHERE id = ?1) WHERE id = ?2",
            [id, id2],
        )?;
        Ok(())
    })
    .await
    .unwrap();
    assert!(matches!(
        vault.reveal_for_request(&db, id2).await,
        Err(Error::SecretUnreadable(_))
    ));
}

#[tokio::test]
async fn provider_key_set_replace_clear() {
    let db = Db::open(&temp_dir("provider-key")).unwrap();
    let vault = Vault::new(Arc::new(Memory::default()));
    let p = db
        .add_provider(NewProvider::api("x", "anthropic", "http://h"))
        .await
        .unwrap();
    assert!(vault.set_provider_key(&db, p.id, "x", "one").await.unwrap());
    let first = db
        .get_provider(p.id)
        .await
        .unwrap()
        .unwrap()
        .key_secret_id
        .unwrap();
    vault.set_provider_key(&db, p.id, "x", "two").await.unwrap();
    let again = db
        .get_provider(p.id)
        .await
        .unwrap()
        .unwrap()
        .key_secret_id
        .unwrap();
    assert_eq!(first, again);
    assert_eq!(
        vault
            .reveal_for_request(&db, again)
            .await
            .unwrap()
            .as_deref(),
        Some("two")
    );
    assert!(db.clear_provider_key(p.id).await.unwrap());
    assert_eq!(
        db.get_provider(p.id).await.unwrap().unwrap().key_secret_id,
        None
    );
    assert_eq!(vault.reveal_for_request(&db, again).await.unwrap(), None);
    assert!(!vault.set_provider_key(&db, 999, "x", "v").await.unwrap());
    // deleting a service deletes its key too
    vault
        .set_provider_key(&db, p.id, "x", "three")
        .await
        .unwrap();
    assert!(db.delete_provider(p.id).await.unwrap());
    let left: i64 = db
        .read(|c| Ok(c.query_row("SELECT COUNT(*) FROM secrets", [], |r| r.get(0))?))
        .await
        .unwrap();
    assert_eq!(left, 0);
}

// FR-sec-1
#[cfg(unix)]
#[tokio::test]
async fn master_key_file_is_0600() {
    use std::os::unix::fs::PermissionsExt;
    let dir = temp_dir("master-file");
    let db = Db::open(&dir).unwrap();
    let vault = Vault::new(Arc::new(FileSource::new(&dir)));
    vault.put(&db, "a", CANARY).await.unwrap();
    let mode = std::fs::metadata(dir.join("master.key"))
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600);
    // A restarted process finds the same key.
    let again = Vault::new(Arc::new(FileSource::new(&dir)));
    assert_eq!(
        again.reveal_for_request(&db, 1).await.unwrap().as_deref(),
        Some(CANARY)
    );
}

// FR-sec-2
#[tokio::test]
async fn undecryptable_master_key_stops() {
    let dir = temp_dir("master-bad");
    let db = Db::open(&dir).unwrap();
    // Garbage in master.key: an error, and the file is left alone.
    std::fs::write(dir.join("master.key"), "not a key").unwrap();
    let vault = Vault::new(Arc::new(FileSource::new(&dir)));
    assert!(matches!(
        vault.put(&db, "a", "v").await,
        Err(Error::MasterKey(_))
    ));
    assert_eq!(
        std::fs::read_to_string(dir.join("master.key")).unwrap(),
        "not a key"
    );
    // An unreadable source never leads to a new key.
    let broken = Arc::new(Memory {
        broken: true,
        ..Memory::default()
    });
    let vault = Vault::new(broken.clone());
    assert!(vault.put(&db, "a", "v").await.is_err());
    assert_eq!(*broken.key.lock().unwrap(), None);
    // A lost key with secrets in the database: stop, do not make a new one.
    let good = Arc::new(Memory::default());
    let id = Vault::new(good.clone()).put(&db, "a", "v").await.unwrap();
    let lost = Arc::new(Memory::default());
    let vault = Vault::new(lost.clone());
    assert!(vault.put(&db, "b", "v").await.is_err());
    assert!(vault.reveal_for_request(&db, id).await.is_err());
    assert_eq!(*lost.key.lock().unwrap(), None);
    // The wrong key: the secret reports itself unreadable.
    let other = Arc::new(Memory::default());
    other.create(&[7; 32]).unwrap();
    assert!(matches!(
        Vault::new(other).reveal_for_request(&db, id).await,
        Err(Error::SecretUnreadable(_))
    ));
}

// NFR-sec-4
#[test]
fn the_key_file_is_written_whole_or_not_at_all() {
    let dir = temp_dir("master-atomic");
    let src = FileSource::new(&dir);
    let path = dir.join("master.key");
    // a crash half way through an earlier write left only its temp file behind
    std::fs::write(dir.join("master.key.1.tmp"), "half").unwrap();
    assert_eq!(src.read().unwrap(), None);
    src.create(&[1; 32]).unwrap();
    assert_eq!(src.read().unwrap(), Some([1; 32]));
    // create never replaces a key that is there
    assert!(src.create(&[2; 32]).is_err());
    assert_eq!(src.read().unwrap(), Some([1; 32]));
    src.replace(&[3; 32]).unwrap();
    assert_eq!(src.read().unwrap(), Some([3; 32]));
    assert_eq!(std::fs::read_to_string(&path).unwrap().len(), 64);
    // no temp file of ours is left
    let ours = format!("master.key.{}.tmp", std::process::id());
    assert!(!dir.join(ours).exists());
}
