//! Backups of everything (FR-set-22, 23): one `.db` file holding a snapshot
//! of the database and, in a table of their own, the files under `files/`.
//! The master key is never in it: secrets stay sealed, and only the recovery
//! key opens them on another computer.

mod keep;
mod restore;
#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use rusqlite::{Connection, OpenFlags, OptionalExtension, params};

use crate::Db;
use crate::error::{Error, Result};
use crate::settings::now_ms;

pub use keep::{DAYS_KEPT, WEEKS_KEPT, kept};
pub use restore::{Candidate, RESTORE_DIR, finish_restore, inspect, stage_restore};

/// The table in a backup file that holds the files of `files/`.
const FILES_TABLE: &str = "backup_files";
/// The table in a backup file that says when it was made.
const META_TABLE: &str = "backup_meta";
/// The folder under the data folder that holds the stored files.
const FILES_DIR: &str = "files";

/// One backup file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupInfo {
    /// Where it is.
    pub path: PathBuf,
    /// Its file name.
    pub name: String,
    /// When the snapshot was taken (ms).
    pub at_ms: i64,
    /// Size in bytes.
    pub bytes: u64,
}

/// What making a backup did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Made {
    /// The new file.
    pub info: BackupInfo,
    /// Files of `files/` put in it.
    pub files: u64,
    /// How long it took.
    pub took: Duration,
}

/// Whether `name` is a stored file's name: lowercase hex, never a path.
pub(crate) fn file_name_ok(name: &str) -> bool {
    (1..=128).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

/// Flush a folder, so a new name in it is on the disk too.
pub(crate) fn sync_dir(dir: &Path) -> Result<()> {
    std::fs::File::open(dir)
        .and_then(|d| d.sync_all())
        .map_err(|e| Error::io(dir, e))
}

fn sync_file(path: &Path) -> Result<()> {
    std::fs::File::open(path)
        .and_then(|f| f.sync_all())
        .map_err(|e| Error::io(path, e))
}

impl Db {
    /// The data folder this database lives in.
    pub fn data_dir(&self) -> PathBuf {
        self.path()
            .parent()
            .map_or_else(|| PathBuf::from("."), Path::to_path_buf)
    }

    /// The newest `backup.done` or `backup.failed` event: how the last backup went.
    pub async fn last_backup_event(&self) -> Result<Option<crate::Event>> {
        self.last_event_of(&["backup.done", "backup.failed"]).await
    }

    /// Make a backup named `name` in `dir` while everything goes on: the
    /// snapshot is read on a connection of its own, never on the writer
    /// (NFR-set-4). The file only gets its name once it is complete.
    pub async fn backup_into(&self, dir: &Path, name: &str) -> Result<Made> {
        let (src, data, dir, name) = (
            self.path().to_path_buf(),
            self.data_dir(),
            dir.to_path_buf(),
            name.to_owned(),
        );
        tokio::task::spawn_blocking(move || make(&src, &data, &dir, &name))
            .await
            .map_err(|_| Error::WriterGone)?
    }
}

fn make(src: &Path, data: &Path, dir: &Path, name: &str) -> Result<Made> {
    let started = Instant::now();
    std::fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;
    let part = dir.join(format!(".{name}.part"));
    let _ = std::fs::remove_file(&part);
    let done = (|| {
        let at_ms = now_ms();
        snapshot(src, &part)?;
        let files = add_files(&part, &data.join(FILES_DIR), at_ms)?;
        sync_file(&part)?;
        Ok(files)
    })();
    let files = match done {
        Ok(n) => n,
        Err(e) => {
            let _ = std::fs::remove_file(&part);
            return Err(e);
        }
    };
    let path = dir.join(name);
    std::fs::rename(&part, &path).map_err(|e| Error::io(&path, e))?;
    sync_dir(dir)?;
    let info = read_info(&path)?.ok_or(Error::BadBackup("backup_broken"))?;
    Ok(Made {
        info,
        files,
        took: started.elapsed(),
    })
}

/// A consistent copy of the database at one moment, from a read-only connection.
fn snapshot(src: &Path, part: &Path) -> Result<()> {
    let conn = Connection::open_with_flags(
        src,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    conn.busy_timeout(Duration::from_secs(30))?;
    conn.execute("VACUUM INTO ?1", [part.to_string_lossy()])?;
    Ok(())
}

/// Put the stored files and the time into the copy; the number of files.
fn add_files(part: &Path, files_dir: &Path, at_ms: i64) -> Result<u64> {
    let mut out = Connection::open(part)?;
    out.pragma_update(None, "journal_mode", "DELETE")?;
    let tx = out.transaction()?;
    tx.execute_batch(&format!(
        "CREATE TABLE {META_TABLE} (key TEXT PRIMARY KEY, value TEXT NOT NULL);
         CREATE TABLE {FILES_TABLE} (name TEXT PRIMARY KEY, data BLOB NOT NULL);"
    ))?;
    tx.execute(
        &format!("INSERT INTO {META_TABLE} (key, value) VALUES ('at_ms', ?1)"),
        [at_ms.to_string()],
    )?;
    let mut n = 0u64;
    if let Ok(entries) = std::fs::read_dir(files_dir) {
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if !file_name_ok(&name) || !e.file_type().is_ok_and(|t| t.is_file()) {
                continue;
            }
            // gone since the listing (cleaned up): it is not needed then
            let Ok(bytes) = std::fs::read(e.path()) else {
                continue;
            };
            tx.execute(
                &format!("INSERT INTO {FILES_TABLE} (name, data) VALUES (?1, ?2)"),
                params![name, bytes],
            )?;
            n += 1;
        }
    }
    tx.commit()?;
    Ok(n)
}

/// When a backup file was made: what it says, else when the file was written.
fn read_info(path: &Path) -> Result<Option<BackupInfo>> {
    let meta = std::fs::metadata(path).map_err(|e| Error::io(path, e))?;
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let has: Option<String> = conn
        .query_row(
            "SELECT name FROM sqlite_master WHERE type = 'table' AND name = ?1",
            [META_TABLE],
            |r| r.get(0),
        )
        .optional()?;
    if has.is_none() {
        return Ok(None);
    }
    let at: Option<String> = conn
        .query_row(
            &format!("SELECT value FROM {META_TABLE} WHERE key = 'at_ms'"),
            [],
            |r| r.get(0),
        )
        .optional()?;
    let Some(at_ms) = at.and_then(|t| t.parse().ok()) else {
        return Ok(None);
    };
    Ok(Some(BackupInfo {
        name: path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        path: path.to_path_buf(),
        at_ms,
        bytes: meta.len(),
    }))
}

/// The backups in `dir`, newest first: the `.db` files that say they are
/// one (the copies made before an upgrade and other files are left out).
pub fn list_backups(dir: &Path) -> Vec<BackupInfo> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<BackupInfo> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "db"))
        .filter_map(|p| read_info(&p).ok().flatten())
        .collect();
    out.sort_by(|a, b| b.at_ms.cmp(&a.at_ms).then_with(|| b.name.cmp(&a.name)));
    out
}

/// Remove the backups in `dir` that [`kept`] does not keep; how many went.
/// `day_of` turns a time into this computer's day number.
pub fn prune_backups(dir: &Path, day_of: &dyn Fn(i64) -> i64) -> usize {
    remove_stale_parts(dir);
    let all = list_backups(dir);
    let keep = kept(&all, day_of);
    all.iter()
        .filter(|b| !keep.iter().any(|(k, _)| k.path == b.path))
        .filter(|b| std::fs::remove_file(&b.path).is_ok())
        .count()
}

/// A `.part` older than this is no backup being written any more.
const PART_STALE: Duration = Duration::from_secs(6 * 3600);

/// Remove what backups cut off half way left (the app was killed while one
/// was written): a `.<name>.part` as big as the whole database, which the
/// next backup never meets again because every backup has its own name.
fn remove_stale_parts(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for path in entries.flatten().map(|e| e.path()) {
        let part = path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.starts_with('.') && n.ends_with(".part"));
        let stale = std::fs::metadata(&path)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|age| age > PART_STALE);
        if part && stale {
            let _ = std::fs::remove_file(&path);
        }
    }
}
