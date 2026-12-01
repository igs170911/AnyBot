//! SQLite storage: one database file, forward-only migrations, an event table.

mod auth;
mod error;
mod events;
mod migrate;
mod providers;
mod settings;

#[cfg(test)]
mod tests;

mod writer;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use rusqlite::Connection;

pub use auth::Device;
pub use error::{Error, Result};
pub use events::{Event, NewEvent};
pub use migrate::{MIGRATIONS, Migration};
pub use providers::{NewProvider, Provider};
pub use settings::{Source, Target, ViewCtx};

use writer::{Readers, Writer};

/// Handle to the database in a data directory. Cheap to clone.
#[derive(Debug, Clone)]
pub struct Db {
    inner: Arc<Inner>,
}

#[derive(Debug)]
struct Inner {
    path: PathBuf,
    version: u32,
    writer: Writer,
    readers: Readers,
    notify: tokio::sync::broadcast::Sender<u64>,
}

impl Db {
    /// Open (creating if needed) `<data_dir>/anybot.db` and migrate it.
    pub fn open(data_dir: &Path) -> Result<Self> {
        Self::open_with(data_dir, MIGRATIONS)
    }

    pub(crate) fn open_with(data_dir: &Path, migrations: &[Migration]) -> Result<Self> {
        std::fs::create_dir_all(data_dir).map_err(|e| Error::io(data_dir, e))?;
        let path = data_dir.join("anybot.db");
        let version = migrate::migrate(data_dir, &path, migrations)?;
        let write_conn = Connection::open(&path)?;
        migrate::set_pragmas(&write_conn)?;
        Ok(Self {
            inner: Arc::new(Inner {
                writer: Writer::start(write_conn)?,
                readers: Readers::new(path.clone()),
                notify: tokio::sync::broadcast::channel(1024).0,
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
    pub(crate) async fn write<T, F>(&self, f: F) -> Result<T>
    where
        T: Send + 'static,
        F: FnOnce(&mut Connection) -> Result<T> + Send + 'static,
    {
        self.inner.writer.run(f).await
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

/// Name of the storage layer, used to prove the crate links.
pub fn name() -> &'static str {
    "store"
}
