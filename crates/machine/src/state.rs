//! What a hand keeps in its data folder after it paired: where the host is, which authority to trust, which machine it is.
//! The key itself is a secret of the hand's own vault (FR-sec-3).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The file, next to the hand's database.
pub const FILE: &str = "hand.json";

/// A paired hand.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Saved {
    /// The host's address, `ip` or `ip:port`.
    pub host: String,
    /// The host's name, for messages.
    pub host_name: String,
    /// This machine's number on the host.
    pub machine_id: i64,
    /// The authority that signs the host's certificate; the only one trusted.
    pub root_pem: String,
    /// Fingerprint of that authority.
    pub fingerprint: String,
    /// The secret holding the key.
    pub key_secret_id: i64,
}

fn path(dir: &Path) -> PathBuf {
    dir.join(FILE)
}

impl Saved {
    /// Read what `dir` keeps; `None` when this folder never paired.
    pub fn load(dir: &Path) -> Option<Self> {
        serde_json::from_str(&std::fs::read_to_string(path(dir)).ok()?).ok()
    }

    /// Keep it.
    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        let text = serde_json::to_string_pretty(self)?;
        std::fs::write(path(dir), text)
    }

    /// Forget it (the host removed this machine).
    pub fn forget(dir: &Path) {
        let _ = std::fs::remove_file(path(dir));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_state_is_kept_and_forgotten() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/machine-tests/state");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(Saved::load(&dir), None);
        let s = Saved {
            host: "10.0.0.2:7700".into(),
            host_name: "main".into(),
            machine_id: 2,
            root_pem: "pem".into(),
            fingerprint: "AA".into(),
            key_secret_id: 7,
        };
        s.save(&dir).unwrap();
        assert_eq!(Saved::load(&dir), Some(s));
        Saved::forget(&dir);
        assert_eq!(Saved::load(&dir), None);
    }
}
