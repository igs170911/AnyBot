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

/// Default data directory (`~/.local/share/anybot`; on a Mac `~/Library/Application
/// Support/AnyBot2`), resolved via `dirs`.
pub fn default_data_dir() -> Result<PathBuf, String> {
    dirs::data_local_dir()
        .map(|d| in_base(&d, cfg!(target_os = "macos")))
        .ok_or_else(|| "cannot find the home folder, pass --data <dir>".to_string())
}

/// The data directory under `base`. A Mac's disk ignores case, so `anybot` there is the old
/// AnyBot's own `AnyBot` folder (its lock, attachments, skills…): a Mac uses `AnyBot2`, except
/// when this AnyBot already keeps its database in the shared folder and `AnyBot2` is not there.
fn in_base(base: &Path, mac: bool) -> PathBuf {
    let shared = base.join("anybot");
    if !mac {
        return shared;
    }
    let own = base.join("AnyBot2");
    if !own.exists() && shared.join("anybot.db").is_file() {
        return shared;
    }
    own
}

/// Create the directory if missing and take an exclusive lock on
/// `<dir>/anybot.lock`. A second process on the same directory is refused.
pub fn open(dir: &Path) -> Result<DataDir, String> {
    fs::create_dir_all(dir).map_err(|e| format!("cannot create folder {}: {e}", dir.display()))?;
    let lock_path = dir.join("anybot.lock");
    let file = File::options()
        .create(true)
        // Windows does not lock a file that is only open for appending
        .read(true)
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
    fn a_mac_keeps_apart_from_the_old_anybot_folder() {
        let base = temp_dir("mac_base");
        fs::create_dir_all(base.join("anybot")).unwrap();
        assert_eq!(in_base(&base, false), base.join("anybot"));
        // the old AnyBot's folder (no anybot.db): a new one beside it
        assert_eq!(in_base(&base, true), base.join("AnyBot2"));
        // this AnyBot already lives there: it stays
        fs::write(base.join("anybot/anybot.db"), b"").unwrap();
        assert_eq!(in_base(&base, true), base.join("anybot"));
        fs::create_dir_all(base.join("AnyBot2")).unwrap();
        assert_eq!(in_base(&base, true), base.join("AnyBot2"));
    }

    #[test]
    fn second_instance_is_refused() {
        let dir = temp_dir("second_instance_is_refused");
        let first = open(&dir).unwrap();
        let err = open(&dir).unwrap_err();
        assert!(err.contains("another AnyBot"));
        drop(first);
        // a child another test just forked can hold the lock's file until its exec
        let again = (0..200).any(|_| {
            open(&dir).is_ok() || {
                std::thread::sleep(std::time::Duration::from_millis(10));
                false
            }
        });
        assert!(again);
    }
}
