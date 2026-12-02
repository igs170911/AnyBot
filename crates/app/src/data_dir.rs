//! The data directory: creation and the single-instance lock.

use std::fs::{self, File, TryLockError};
use std::path::{Path, PathBuf};

/// An opened data directory. The lock is held until this value is dropped.
#[derive(Debug)]
pub struct DataDir {
    path: PathBuf,
    _lock: File,
}

impl DataDir {
    /// The directory path.
    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// Default data directory (`~/.local/share/anybot`), resolved via `dirs`.
pub fn default_data_dir() -> Result<PathBuf, String> {
    dirs::data_local_dir()
        .map(|d| d.join("anybot"))
        .ok_or_else(|| "cannot find the home folder, pass --data <dir>".to_string())
}

/// Create the directory if missing and take an exclusive lock on
/// `<dir>/anybot.lock`. A second process on the same directory is refused.
pub fn open(dir: &Path) -> Result<DataDir, String> {
    fs::create_dir_all(dir).map_err(|e| format!("cannot create folder {}: {e}", dir.display()))?;
    let lock_path = dir.join("anybot.lock");
    let file = File::options()
        .create(true)
        .append(true)
        .open(&lock_path)
        .map_err(|e| format!("cannot open {}: {e}", lock_path.display()))?;
    match file.try_lock() {
        Ok(()) => Ok(DataDir {
            path: dir.to_path_buf(),
            _lock: file,
        }),
        Err(TryLockError::WouldBlock) => Err(format!(
            "folder {} is already used by another AnyBot, stop it first",
            dir.display()
        )),
        Err(TryLockError::Error(e)) => Err(format!("cannot lock {}: {e}", lock_path.display())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp")
            .join(name);
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn data_dir_is_created() {
        let dir = temp_dir("data_dir_is_created").join("a/b");
        let opened = open(&dir).unwrap();
        assert!(dir.is_dir());
        assert!(dir.join("anybot.lock").is_file());
        assert_eq!(opened.path(), dir);
    }

    #[test]
    fn second_instance_is_refused() {
        let dir = temp_dir("second_instance_is_refused");
        let first = open(&dir).unwrap();
        let err = open(&dir).unwrap_err();
        assert!(err.contains("another AnyBot"));
        drop(first);
        assert!(open(&dir).is_ok());
    }
}
