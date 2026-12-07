//! Where the 32-byte master key lives: the OS keyring, or a file next to the database.

use std::fs::OpenOptions;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use zeroize::Zeroize;

use crate::error::{Error, Result};

/// How long the keyring may take to answer before it counts as not there.
const KEYRING_WAIT: std::time::Duration = std::time::Duration::from_secs(10);

/// Length of the master key in bytes.
pub const KEY_LEN: usize = 32;

/// A raw master key.
pub type Key = [u8; KEY_LEN];

/// A place the master key can be read from and stored in.
pub trait KeySource: Send + Sync + std::fmt::Debug {
    /// The key, or `None` if none was ever stored here. An error means a key
    /// may exist but cannot be read; the caller must then stop.
    fn read(&self) -> Result<Option<Key>>;
    /// Store a new key. Must not replace an existing one.
    fn create(&self, key: &Key) -> Result<()>;
    /// Store `key` even if another one is there. Only for restoring from the
    /// recovery key, after the key was proven to open the stored secrets.
    fn replace(&self, key: &Key) -> Result<()> {
        self.create(key)
    }
}

fn to_hex(key: &Key) -> String {
    key.iter().map(|b| format!("{b:02x}")).collect()
}

fn from_hex(text: &str) -> Result<Key> {
    let text = text.trim();
    let bad = || Error::master_key("master_key_format", &[]);
    if text.len() != KEY_LEN * 2 || !text.is_ascii() {
        return Err(bad());
    }
    let mut key = [0u8; KEY_LEN];
    for (i, byte) in key.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[i * 2..i * 2 + 2], 16).map_err(|_| bad())?;
    }
    Ok(key)
}

/// The key in `<data_dir>/master.key`, readable by its owner only.
#[derive(Debug, Clone)]
pub struct FileSource {
    path: PathBuf,
}

impl FileSource {
    /// The file `master.key` in `data_dir`.
    pub fn new(data_dir: &Path) -> Self {
        Self {
            path: data_dir.join("master.key"),
        }
    }
}

impl KeySource for FileSource {
    fn read(&self) -> Result<Option<Key>> {
        match std::fs::read_to_string(&self.path) {
            Ok(text) => from_hex(&text).map(Some),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            Err(e) => Err(Error::master_key(
                "master_key_unreadable",
                &[
                    ("path", &self.path.display().to_string()),
                    ("why", &e.to_string()),
                ],
            )),
        }
    }

    fn create(&self, key: &Key) -> Result<()> {
        let tmp = self.write_temp(key)?;
        // a link cannot replace a file that is there: the key appears whole or not at all
        let linked = match std::fs::hard_link(&tmp, &self.path) {
            // a file system without links: rename, after one more look
            Err(e) if e.kind() != ErrorKind::AlreadyExists && !self.path.exists() => {
                std::fs::rename(&tmp, &self.path)
            }
            other => other,
        };
        let _ = std::fs::remove_file(&tmp);
        linked.map_err(|e| Error::io(&self.path, e))?;
        self.sync_dir()
    }

    fn replace(&self, key: &Key) -> Result<()> {
        let tmp = self.write_temp(key)?;
        if let Err(e) = std::fs::rename(&tmp, &self.path) {
            let _ = std::fs::remove_file(&tmp);
            return Err(Error::io(&self.path, e));
        }
        self.sync_dir()
    }
}

impl FileSource {
    /// The key written to a new file next to `master.key` and flushed to the
    /// disk (NFR-sec-4): a crash while writing leaves only that file.
    fn write_temp(&self, key: &Key) -> Result<PathBuf> {
        let tmp = self
            .path
            .with_extension(format!("key.{}.tmp", std::process::id()));
        let io = |e: std::io::Error| Error::io(&tmp, e);
        let mut opts = OpenOptions::new();
        opts.write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut opts, 0o600);
        let mut file = opts.open(&tmp).map_err(io)?;
        let mut text = to_hex(key);
        let written = file
            .write_all(text.as_bytes())
            .and_then(|()| file.sync_all());
        text.zeroize();
        if let Err(e) = written {
            let _ = std::fs::remove_file(&tmp);
            return Err(io(e));
        }
        Ok(tmp)
    }

    /// Flush the folder, so the new name is on the disk too.
    fn sync_dir(&self) -> Result<()> {
        let Some(dir) = self.path.parent() else {
            return Ok(());
        };
        std::fs::File::open(dir)
            .and_then(|d| d.sync_all())
            .map_err(|e| Error::io(dir, e))
    }
}

/// The key in the OS keyring (on Linux, the Secret Service).
#[derive(Debug, Clone)]
pub struct KeyringSource {
    account: String,
}

impl KeyringSource {
    /// The entry for one data directory; two directories never share a key.
    pub fn new(data_dir: &Path) -> Self {
        let dir = std::fs::canonicalize(data_dir).unwrap_or_else(|_| data_dir.to_path_buf());
        Self {
            account: format!("master:{}", dir.display()),
        }
    }

    /// Runs `f` on the keyring entry, giving up after [`KEYRING_WAIT`]: a locked keyring asks for its
    /// password on a screen nobody may be looking at (a background service on a computer that logs in
    /// by itself), and would hold the host's start forever. The given-up call is left to end by itself.
    fn with_entry<T: Send + 'static>(
        &self,
        f: impl FnOnce(&keyring::Entry) -> std::result::Result<T, keyring::Error> + Send + 'static,
    ) -> std::result::Result<T, keyring::Error> {
        let account = self.account.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::Builder::new()
            .name("anybot-keyring".into())
            .spawn(move || {
                let _ = tx.send(keyring::Entry::new("anybot", &account).and_then(|e| f(&e)));
            })
            .map_err(|e| keyring::Error::PlatformFailure(Box::new(e)))?;
        rx.recv_timeout(KEYRING_WAIT).unwrap_or_else(|_| {
            Err(keyring::Error::NoStorageAccess(Box::new(
                std::io::Error::new(
                    ErrorKind::TimedOut,
                    "the keyring did not answer (locked, waiting for its password?)",
                ),
            )))
        })
    }

    /// `Err` when there is no usable keyring; `Ok(None)` when it has no key.
    fn read_raw(&self) -> std::result::Result<Option<String>, keyring::Error> {
        match self.with_entry(keyring::Entry::get_password) {
            Ok(p) => Ok(Some(p)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(e),
        }
    }
}

impl KeySource for KeyringSource {
    fn read(&self) -> Result<Option<Key>> {
        match self.read_raw() {
            Ok(Some(text)) => from_hex(&text).map(Some),
            Ok(None) => Ok(None),
            Err(e) => Err(Error::master_key(
                "keyring_unusable",
                &[("why", &e.to_string())],
            )),
        }
    }

    fn create(&self, key: &Key) -> Result<()> {
        let fail =
            |e: keyring::Error| Error::master_key("keyring_unusable", &[("why", &e.to_string())]);
        let hex = to_hex(key);
        self.with_entry(move |e| e.set_password(&hex))
            .map_err(fail)?;
        // Prove it was really stored before anything gets encrypted with it.
        match self.read_raw().map_err(fail)? {
            Some(text) if from_hex(&text)? == *key => Ok(()),
            _ => Err(Error::master_key("keyring_forgot", &[])),
        }
    }

    fn replace(&self, key: &Key) -> Result<()> {
        // `set_password` overwrites, so this is the same as creating.
        self.create(key)
    }
}

/// The usual setup: the file if it exists, else the keyring, and when a new
/// key is needed the keyring first, the file if there is no keyring.
#[derive(Debug)]
pub struct Standard {
    file: FileSource,
    keyring: KeyringSource,
}

impl Standard {
    /// Sources for one data directory.
    pub fn new(data_dir: &Path) -> Self {
        Self {
            file: FileSource::new(data_dir),
            keyring: KeyringSource::new(data_dir),
        }
    }
}

impl KeySource for Standard {
    fn read(&self) -> Result<Option<Key>> {
        if let Some(k) = self.file.read()? {
            return Ok(Some(k));
        }
        match self.keyring.read_raw() {
            Ok(Some(text)) => from_hex(&text).map(Some),
            // Nothing there, or no keyring on this machine: no key known yet.
            // (The vault refuses to make one if secrets are already stored.)
            Ok(None) | Err(_) => Ok(None),
        }
    }

    fn create(&self, key: &Key) -> Result<()> {
        match self.keyring.create(key) {
            Ok(()) => Ok(()),
            Err(_) => self.file.create(key),
        }
    }

    fn replace(&self, key: &Key) -> Result<()> {
        // `read` prefers the file, so a key that lives there is fixed there.
        if self.file.read().is_ok_and(|k| k.is_some()) || self.keyring.replace(key).is_err() {
            return self.file.replace(key);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // FR-sec-1
    #[test]
    fn hex_roundtrip_and_garbage() {
        let key = [0xAB; KEY_LEN];
        assert_eq!(from_hex(&to_hex(&key)).unwrap(), key);
        assert!(from_hex("zz").is_err());
        assert!(from_hex(&"é".repeat(32)).is_err());
    }
}
