//! How far the host has this hand's background command events, kept in the hand's folder so that neither a dropped
//! line nor a restart of either side loses one (INV-job-2).

use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};

use crate::Saved;

/// The file, next to `hand.json`.
const FILE: &str = "hand-jobs.json";

/// What the file holds: the pairing it counts for, and the newest event that host said it has.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Kept {
    machine_id: i64,
    fingerprint: String,
    seq: u64,
}

pub(crate) struct JobCursor {
    path: PathBuf,
    machine_id: i64,
    fingerprint: String,
    seen: Mutex<Option<u64>>,
}

impl JobCursor {
    /// The cursor `dir` keeps for this pairing; one kept for another pairing does not count.
    pub fn load(dir: &Path, saved: &Saved) -> Self {
        let path = dir.join(FILE);
        let seen = std::fs::read_to_string(&path)
            .ok()
            .and_then(|t| serde_json::from_str::<Kept>(&t).ok())
            .filter(|k| k.machine_id == saved.machine_id && k.fingerprint == saved.fingerprint)
            .map(|k| k.seq);
        Self {
            path,
            machine_id: saved.machine_id,
            fingerprint: saved.fingerprint.clone(),
            seen: Mutex::new(seen),
        }
    }

    /// A host that was told nothing yet hears only of what comes after `tail`.
    pub fn begin_at(&self, tail: u64) {
        if self
            .seen
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_none()
        {
            self.saw(tail);
        }
    }

    /// The newest event the host has.
    pub fn seen(&self) -> u64 {
        self.seen
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .unwrap_or(0)
    }

    /// The host has everything up to `seq`.
    pub fn saw(&self, seq: u64) {
        let mut seen = self.seen.lock().unwrap_or_else(PoisonError::into_inner);
        if seen.is_some_and(|s| s >= seq) {
            return;
        }
        *seen = Some(seq);
        let kept = Kept {
            machine_id: self.machine_id,
            fingerprint: self.fingerprint.clone(),
            seq,
        };
        // written aside and moved into place, so a stop in between leaves the old one
        let aside = self.path.with_extension("json.new");
        let done = serde_json::to_string(&kept)
            .map_err(std::io::Error::other)
            .and_then(|t| std::fs::write(&aside, t))
            .and_then(|()| std::fs::rename(&aside, &self.path));
        if let Err(e) = done {
            eprintln!("could not keep how far the host has the background commands: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn saved(machine_id: i64) -> Saved {
        Saved {
            host: "10.0.0.2:7700".into(),
            host_name: "main".into(),
            machine_id,
            root_pem: "pem".into(),
            fingerprint: "AA".into(),
            key_secret_id: 7,
        }
    }

    #[test]
    fn it_is_kept_for_its_pairing_and_only_goes_forward() {
        let dir = anybot_store::scratch::path("machine-tests", "job-cursor");
        std::fs::create_dir_all(&dir).unwrap();
        let c = JobCursor::load(&dir, &saved(2));
        c.begin_at(5);
        c.saw(9);
        c.saw(7);
        assert_eq!(c.seen(), 9);
        let again = JobCursor::load(&dir, &saved(2));
        again.begin_at(100);
        assert_eq!(
            again.seen(),
            9,
            "what came while it was away is still to be told"
        );
        let other = JobCursor::load(&dir, &saved(3));
        other.begin_at(100);
        assert_eq!(other.seen(), 100, "another host is told nothing of before");
    }
}
