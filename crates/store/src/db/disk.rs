//! A full disk (wiki 11, 「磁碟滿了」): the first write that SQLite or the
//! file system refuses for lack of space puts the store in the `full` state.
//! While it lasts every write is refused at once with [`Error::DiskFull`], so
//! nothing is done that cannot be recorded; [`Db::probe_disk`] (called every
//! few seconds by the server) tries a real write and clears the state when it
//! goes through.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use rusqlite::ErrorCode;
use serde_json::json;
use tokio::sync::watch;

use super::Db;
use crate::error::{Error, Result};
use crate::events::{NewEvent, insert, now_ms};

/// The state of the disk as the writer saw it last.
#[derive(Debug)]
pub(crate) struct Disk {
    full: watch::Sender<bool>,
    since_ms: Mutex<i64>,
    /// Test hook: every write fails as if the disk were full.
    injected: AtomicBool,
}

impl Disk {
    pub(crate) fn new() -> Self {
        Self {
            full: watch::channel(false).0,
            since_ms: Mutex::new(0),
            injected: AtomicBool::new(false),
        }
    }

    fn mark_full(&self) {
        let was = self.full.send_replace(true);
        if !was && let Ok(mut s) = self.since_ms.lock() {
            *s = now_ms();
        }
    }

    fn since(&self) -> i64 {
        self.since_ms.lock().map_or(0, |s| *s)
    }
}

impl Error {
    /// Whether this is a write refused for lack of disk space.
    pub fn is_disk_full(&self) -> bool {
        match self {
            Self::DiskFull => true,
            Self::Sqlite(rusqlite::Error::SqliteFailure(e, _)) => e.code == ErrorCode::DiskFull,
            Self::Io { source, .. } => source.kind() == std::io::ErrorKind::StorageFull,
            _ => false,
        }
    }
}

impl Db {
    /// Whether writes are refused because the disk is full.
    pub fn disk_full(&self) -> bool {
        *self.inner.disk.full.borrow()
    }

    /// Changes of [`Db::disk_full`], to stop the Bots when it turns `true`.
    pub fn watch_disk_full(&self) -> watch::Receiver<bool> {
        self.inner.disk.full.subscribe()
    }

    /// Fail every write as a full disk would (`true`), or stop doing so.
    /// For tests only: nobody fills a real disk to test this.
    #[cfg(any(test, feature = "test-support"))]
    pub fn simulate_disk_full(&self, on: bool) {
        self.inner.disk.injected.store(on, Ordering::SeqCst);
    }

    /// Write on the writer, for a refusal for lack of space to put the store in the `full` state.
    pub(crate) async fn write_checked<T, F>(&self, f: F) -> Result<T>
    where
        T: Send + 'static,
        F: FnOnce(&mut rusqlite::Connection) -> Result<T> + Send + 'static,
    {
        let disk = &self.inner.disk;
        let out = if disk.injected.load(Ordering::SeqCst) {
            Err(Error::Sqlite(rusqlite::Error::SqliteFailure(
                rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_FULL),
                None,
            )))
        } else {
            self.inner.writer.run(f).await
        };
        match out {
            Err(e) if e.is_disk_full() => {
                disk.mark_full();
                Err(Error::DiskFull)
            }
            other => other,
        }
    }

    /// While the disk is full: try one real write, and when it goes through
    /// clear the state (recording that it happened). `true` when writes work.
    pub async fn probe_disk(&self) -> bool {
        if !self.disk_full() {
            return true;
        }
        let since = self.inner.disk.since();
        let e = NewEvent::new(
            "system.disk_full",
            "system",
            json!({ "since_ms": since }).to_string(),
        );
        let notify = self.inner.notify.clone();
        let wrote = self
            .write_checked(move |conn| {
                let (seq, _) = insert(conn, &e)?;
                let _ = notify.send(seq);
                Ok(())
            })
            .await;
        if wrote.is_ok() {
            self.inner.disk.full.send_replace(false);
        }
        wrote.is_ok()
    }
}

#[cfg(test)]
#[path = "disk_tests.rs"]
mod tests;
