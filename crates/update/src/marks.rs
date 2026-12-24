//! The marks an update leaves in `updates/`: `pending.json` while the new
//! program has not started yet, `failed.json` when it could not and the
//! program before came back.

use std::path::Path;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

const PENDING: &str = "pending.json";
const FAILED: &str = "failed.json";

/// An update put in place and not started yet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pending {
    /// The version before.
    pub from: String,
    /// The version put in place.
    pub to: String,
    /// The backup made just before (its file name), to go back to.
    #[serde(default)]
    pub backup: Option<String>,
}

/// An update whose program could not start: the program before is back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Failed {
    /// The version before (running again).
    pub from: String,
    /// The version that did not start.
    pub to: String,
    /// Why, as the new program said it.
    pub why: String,
}

fn write<T: Serialize>(updates: &Path, name: &str, value: &T) -> std::io::Result<()> {
    std::fs::create_dir_all(updates)?;
    let tmp = updates.join(format!(".{name}.tmp"));
    std::fs::write(
        &tmp,
        serde_json::to_vec(value).map_err(std::io::Error::other)?,
    )?;
    // Windows only flushes a file that is open for writing
    std::fs::File::options()
        .read(true)
        .write(cfg!(windows))
        .open(&tmp)?
        .sync_all()?;
    std::fs::rename(&tmp, updates.join(name))
}

fn read<T: DeserializeOwned>(updates: &Path, name: &str) -> Option<T> {
    let bytes = std::fs::read(updates.join(name)).ok()?;
    serde_json::from_slice(&bytes).ok()
}

/// Write the pending mark.
pub fn write_pending(updates: &Path, p: &Pending) -> std::io::Result<()> {
    write(updates, PENDING, p)
}

/// The pending mark, if there is one.
pub fn read_pending(updates: &Path) -> Option<Pending> {
    read(updates, PENDING)
}

/// Remove the pending mark (the new program started).
pub fn clear_pending(updates: &Path) {
    let _ = std::fs::remove_file(updates.join(PENDING));
}

/// Write the failed mark.
pub fn write_failed(updates: &Path, f: &Failed) -> std::io::Result<()> {
    write(updates, FAILED, f)
}

/// The failed mark, removed as it is read: it is told once.
pub fn take_failed(updates: &Path) -> Option<Failed> {
    let f = read(updates, FAILED);
    let _ = std::fs::remove_file(updates.join(FAILED));
    f
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_are_written_read_and_cleared() {
        let d = anybot_store::scratch::path("update-tests", "marks");
        assert_eq!(read_pending(&d), None);
        let p = Pending {
            from: "0.1.0".into(),
            to: "0.2.0".into(),
            backup: Some("anybot-2026.db".into()),
        };
        write_pending(&d, &p).unwrap();
        assert_eq!(read_pending(&d), Some(p));
        clear_pending(&d);
        assert_eq!(read_pending(&d), None);
        let f = Failed {
            from: "0.1.0".into(),
            to: "0.2.0".into(),
            why: "database".into(),
        };
        write_failed(&d, &f).unwrap();
        assert_eq!(take_failed(&d), Some(f));
        assert_eq!(take_failed(&d), None);
    }
}
