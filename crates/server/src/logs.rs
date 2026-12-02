//! Rotating log files under `<data>/logs` (NFR-sys-25): one line per request and per turn
//! step, carrying ids and never message text, arguments or secrets.

mod trace;

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

pub(crate) use trace::{trace_requests, trace_turns};

/// A file is closed and the next one started at this size.
const MAX_BYTES: u64 = 1024 * 1024;
/// Files kept: `anybot.log` and `anybot.log.1` to `.4`.
const KEEP: usize = 5;
const NAME: &str = "anybot.log";

#[derive(Debug)]
struct Open {
    file: Option<File>,
    size: u64,
}

/// The log writer; cheap to clone.
#[derive(Debug, Clone)]
pub struct Logs {
    dir: Arc<PathBuf>,
    open: Arc<Mutex<Open>>,
    next: Arc<AtomicU64>,
    boot: u64,
}

fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0))
}

/// `2026-12-03T02:10:00Z` of a time in seconds.
fn stamp(secs: i64) -> String {
    let t =
        time::OffsetDateTime::from_unix_timestamp(secs).unwrap_or(time::OffsetDateTime::UNIX_EPOCH);
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        t.year(),
        u8::from(t.month()),
        t.day(),
        t.hour(),
        t.minute(),
        t.second()
    )
}

impl Logs {
    /// Logs kept in `dir` (made when the first line is written).
    pub fn new(dir: PathBuf) -> Self {
        Self {
            dir: Arc::new(dir),
            open: Arc::new(Mutex::new(Open {
                file: None,
                size: 0,
            })),
            next: Arc::new(AtomicU64::new(1)),
            boot: u64::try_from(now_secs()).unwrap_or(0),
        }
    }

    /// The id of the next request: unique across restarts.
    pub fn next_id(&self) -> String {
        format!(
            "{:x}-{}",
            self.boot,
            self.next.fetch_add(1, Ordering::Relaxed)
        )
    }

    /// Write one line. A failure to write is dropped: logging never breaks a request.
    pub fn line(&self, text: &str) {
        let Ok(mut open) = self.open.lock() else {
            return;
        };
        let line = format!("{} {}\n", stamp(now_secs()), text.replace('\n', " "));
        if open.file.is_none() || open.size + line.len() as u64 > MAX_BYTES {
            self.rotate(&mut open);
        }
        if let Some(f) = open.file.as_mut()
            && f.write_all(line.as_bytes()).is_ok()
        {
            open.size += line.len() as u64;
        }
    }

    /// Close the current file and start a new one, dropping the oldest past [`KEEP`].
    fn rotate(&self, open: &mut Open) {
        let _ = fs::create_dir_all(self.dir.as_path());
        if open.file.take().is_some() {
            for n in (1..KEEP).rev() {
                let from = self.path(n - 1);
                if n == KEEP - 1 {
                    let _ = fs::remove_file(self.path(n));
                }
                let _ = fs::rename(from, self.path(n));
            }
        }
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.path(0))
            .ok();
        open.size = file
            .as_ref()
            .and_then(|f| f.metadata().ok())
            .map_or(0, |m| m.len());
        open.file = file;
    }

    fn path(&self, n: usize) -> PathBuf {
        if n == 0 {
            self.dir.join(NAME)
        } else {
            self.dir.join(format!("{NAME}.{n}"))
        }
    }

    /// Every kept file, oldest first, as one text.
    pub fn export(&self) -> Vec<u8> {
        let mut all = Vec::new();
        for n in (0..KEEP).rev() {
            if let Ok(bytes) = fs::read(self.path(n)) {
                all.extend(bytes);
            }
        }
        all
    }

    /// Where the files are.
    pub fn dir(&self) -> &Path {
        self.dir.as_path()
    }
}

#[cfg(test)]
mod tests;
