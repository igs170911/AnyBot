//! SQLite storage: one database file, forward-only migrations, an event table.

mod error;
mod migrate;

#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};

pub use error::{Error, Result};
pub use migrate::{MIGRATIONS, Migration};

/// Handle to the database in a data directory.
#[derive(Debug)]
pub struct Db {
    path: PathBuf,
    version: u32,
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
        Ok(Self { path, version })
    }

    /// Schema version the database is at.
    pub fn schema_version(&self) -> u32 {
        self.version
    }

    /// Path of the database file.
    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// Name of the storage layer, used to prove the crate links.
pub fn name() -> &'static str {
    "store"
}
