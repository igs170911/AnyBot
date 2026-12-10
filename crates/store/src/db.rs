//! The database handle: open, migrate, and run work on the writer or readers.

mod disk;
mod migrate;
pub(crate) mod space;
mod writer;

#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use rusqlite::Connection;

use crate::error::{Error, Result};

pub use migrate::{MIGRATIONS, Migration};
use writer::{Readers, Writer};

/// Handle to the database in a data directory. Cheap to clone.
#[derive(Debug, Clone)]
pub struct Db {
    pub(crate) inner: Arc<Inner>,
}

#[derive(Debug)]
pub(crate) struct Inner {
    path: PathBuf,
    version: u32,
    writer: Writer,
    disk: disk::Disk,
    readers: Readers,
    pub(crate) notify: tokio::sync::broadcast::Sender<u64>,
    /// Goes up by one after every committed change to the notes (see [`Db::memory_generation`]).
    pub(crate) memory_gen: tokio::sync::watch::Sender<u64>,
    /// The events of the threads read lately, kept decoded (see [`Db::thread_log`]).
    pub(crate) logs: crate::threads::Logs,
}

impl Db {
    /// Open (creating if needed) `<data_dir>/anybot.db` and migrate it.
    pub fn open(data_dir: &Path) -> Result<Self> {
        Self::open_with(data_dir, MIGRATIONS)
    }

    pub(crate) fn open_with(data_dir: &Path, migrations: &[Migration]) -> Result<Self> {
        std::fs::create_dir_all(data_dir).map_err(|e| Error::io(data_dir, e))?;
        let path = data_dir.join("anybot.db");
        // a restore waiting for this start goes in before anything reads the file (FR-set-24)
        crate::backup::finish_restore(data_dir)?;
        let version = migrate::migrate(data_dir, &path, migrations)?;
        // once, before anything else has the file: later upkeep gives space back in small steps
        if let Err(e) = space::make_incremental(&path) {
            eprintln!("could not switch the database to incremental space reclaim: {e}");
        }
        let mut write_conn = Connection::open(&path)?;
        migrate::set_pragmas(&write_conn)?;
        crate::pack::register(&write_conn)?;
        crate::search_index::rebuild_if_missing(&mut write_conn, version)?;
        crate::tasks::backfill(&mut write_conn)?;
        Ok(Self {
            inner: Arc::new(Inner {
                writer: Writer::start(write_conn)?,
                disk: disk::Disk::new(),
                readers: Readers::new(path.clone()),
                notify: tokio::sync::broadcast::channel(1024).0,
                memory_gen: tokio::sync::watch::channel(0).0,
                logs: crate::threads::Logs::default(),
                path,
                version,
            }),
        })
    }

    /// Schema version the database is at.
    pub fn schema_version(&self) -> u32 {
        self.inner.version
    }

    /// Path of the database file.
    pub fn path(&self) -> &Path {
        &self.inner.path
    }

    /// Run `f` on the single write connection, in order with all other writes.
    /// While the disk is full nothing is written: the answer is [`Error::DiskFull`].
    pub(crate) async fn write<T, F>(&self, f: F) -> Result<T>
    where
        T: Send + 'static,
        F: FnOnce(&mut Connection) -> Result<T> + Send + 'static,
    {
        if self.disk_full() {
            return Err(Error::DiskFull);
        }
        self.write_checked(f).await
    }

    /// Run `f` on a read-only connection.
    pub(crate) async fn read<T, F>(&self, f: F) -> Result<T>
    where
        T: Send + 'static,
        F: FnOnce(&Connection) -> Result<T> + Send + 'static,
    {
        let db = self.clone();
        tokio::task::spawn_blocking(move || db.inner.readers.with(f))
            .await
            .map_err(|_| Error::WriterGone)?
    }
}
