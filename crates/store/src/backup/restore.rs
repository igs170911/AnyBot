//! Putting a backup back (FR-set-24): check it first, get it ready next to
//! the database while AnyBot runs, and swap it in the next time the database
//! is opened, before anything else reads it. Every step can be run again, so
//! a power cut halfway leaves either the old data or the new, never a mix.

#[cfg(test)]
mod bug_props_tests;
#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags, OptionalExtension};

use super::{
    FILES_DIR, FILES_TABLE, META_TABLE, add_files, file_name_ok, packed, pool, read_info, sync_dir,
    sync_file,
};
use crate::MIGRATIONS;
use crate::error::{Error, Result};
use crate::secrets::{FileSource, Key, KeySource};
use crate::settings::now_ms;

/// The folder under the data folder where a restore waits for the restart.
pub const RESTORE_DIR: &str = "restore";
/// Written last: the restore is complete and can be swapped in.
const READY: &str = "ready";
const DB_NAME: &str = "anybot.db";
const KEY_NAME: &str = "master.key";

/// A backup file that passed the checks.
#[derive(Debug, Clone)]
pub struct Candidate {
    /// When it was taken (ms): what it says, else when the file was written.
    pub at_ms: i64,
    /// Its schema version.
    pub version: u32,
    /// One sealed secret in it, to see which key opens them.
    pub(crate) sample: Option<(i64, Vec<u8>, Vec<u8>)>,
}

impl Candidate {
    /// Whether it holds any secret (then the right master key is needed).
    pub fn has_secrets(&self) -> bool {
        self.sample.is_some()
    }
}

/// The settings that stay as this computer has them when a backup goes back
/// in, so the address people use does not change after the restart: port,
/// listen address, https on or off. (The certificates are not settings: they
/// are made again for this computer's names when https is on.)
pub const KEEP_SETTINGS: &[&str] = &["server.port", "server.bind", "server.https"];

fn not_db(_: rusqlite::Error) -> Error {
    Error::BadBackup("backup_not_db")
}

fn has_table(conn: &Connection, name: &str) -> Result<bool> {
    let got: Option<String> = conn
        .query_row(
            "SELECT name FROM sqlite_master WHERE type = 'table' AND name = ?1",
            [name],
            |r| r.get(0),
        )
        .optional()
        .map_err(not_db)?;
    Ok(got.is_some())
}

/// Whether `path` is a compressed backup (and not a plain SQLite file).
pub fn is_compressed(path: &Path) -> bool {
    packed::is_packed(path)
}

/// A scratch name beside `path`, for the plain copy of a compressed backup.
fn plain_beside(path: &Path) -> PathBuf {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned());
    path.with_file_name(format!(".{}.plain.part", name.unwrap_or_default()))
}

/// Check that `path` is an AnyBot backup this version can use: an intact
/// SQLite file (a compressed backup is decompressed to a scratch file beside
/// it for that, and the scratch file removed), with the AnyBot tables, not
/// from a newer version, and with stored files whose names cannot point
/// anywhere else.
pub fn inspect(path: &Path) -> Result<Candidate> {
    if !packed::is_packed(path) {
        return inspect_plain(path);
    }
    let header = packed::read_header(path)?.ok_or(Error::BadBackup("backup_not_db"))?;
    let plain = plain_beside(path);
    let checked = packed::unpack(path, &plain).and_then(|()| inspect_plain(&plain));
    let _ = std::fs::remove_file(&plain);
    checked.map(|c| Candidate {
        at_ms: header.at_ms,
        ..c
    })
}

fn inspect_plain(path: &Path) -> Result<Candidate> {
    let conn =
        Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(not_db)?;
    let check: String = conn
        .query_row("PRAGMA quick_check", [], |r| r.get(0))
        .map_err(not_db)?;
    if check != "ok" {
        return Err(Error::BadBackup("backup_broken"));
    }
    let version: u32 = conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .map_err(not_db)?;
    if version == 0 || !has_table(&conn, "events")? || !has_table(&conn, "secrets")? {
        return Err(Error::BadBackup("backup_not_anybot"));
    }
    if usize::try_from(version).unwrap_or(usize::MAX) > MIGRATIONS.len() {
        return Err(Error::BadBackup("backup_too_new"));
    }
    if has_table(&conn, FILES_TABLE)? {
        let mut st = conn.prepare(&format!("SELECT name FROM {FILES_TABLE}"))?;
        let names = st.query_map([], |r| r.get::<_, String>(0))?;
        for n in names {
            if !file_name_ok(&n?) {
                return Err(Error::BadBackup("backup_broken"));
            }
        }
    }
    let sample = conn
        .query_row(
            "SELECT id, nonce, ciphertext FROM secrets ORDER BY id LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    let at_ms = match read_info(path)? {
        Some(info) => info.at_ms,
        None => modified_ms(path),
    };
    Ok(Candidate {
        at_ms,
        version,
        sample,
    })
}

fn modified_ms(path: &Path) -> i64 {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

/// Get the checked backup `src` ready to replace the database of
/// `data_dir` at the next start: a copy beside it, the stored files put back
/// under `files/`, and with `key` the master key that opens its secrets.
/// The `ready` mark is written last, after everything is on the disk.
pub fn stage_restore(data_dir: &Path, src: &Path, key: Option<&Key>) -> Result<()> {
    let compressed = packed::is_packed(src);
    if !compressed {
        inspect(src)?;
    }
    let dir = data_dir.join(RESTORE_DIR);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).map_err(|e| Error::io(&dir, e))?;
    }
    std::fs::create_dir_all(&dir).map_err(|e| Error::io(&dir, e))?;
    let part = dir.join(format!("{DB_NAME}.part"));
    if compressed {
        // decompressed beside the database first, and checked there, before anything is changed
        packed::unpack(src, &part)?;
        inspect_plain(&part)?;
        let header = packed::read_header(src)?.ok_or(Error::BadBackup("backup_broken"))?;
        let pool = pool::of(src.parent().unwrap_or(Path::new(".")));
        pool::restore(&pool, &header.files, &data_dir.join(FILES_DIR))?;
    } else {
        std::fs::copy(src, &part).map_err(|e| Error::io(&part, e))?;
        unpack_files(&part, &data_dir.join(FILES_DIR))?;
    }
    keep_connection_settings(&data_dir.join(DB_NAME), &part)?;
    sync_file(&part)?;
    let db = dir.join(DB_NAME);
    std::fs::rename(&part, &db).map_err(|e| Error::io(&db, e))?;
    if let Some(k) = key {
        FileSource::new(&dir).create(k)?;
    }
    let ready = dir.join(READY);
    std::fs::write(&ready, b"1").map_err(|e| Error::io(&ready, e))?;
    sync_file(&ready)?;
    sync_dir(&dir)
}

/// Write the backup `src` as one plain file at `to` that has its stored files in it (the form
/// backups had before the pool): what a download is, so it can be restored on another computer.
/// A backup that is already plain is copied.
pub fn export_portable(src: &Path, to: &Path) -> Result<()> {
    let Some(header) = packed::read_header(src)? else {
        std::fs::copy(src, to).map_err(|e| Error::io(to, e))?;
        return Ok(());
    };
    let pool = pool::of(src.parent().unwrap_or(Path::new(".")));
    let made =
        packed::unpack(src, to).and_then(|()| add_files(to, &pool, &header.files, header.at_ms));
    if made.is_err() {
        let _ = std::fs::remove_file(to);
    }
    made
}

/// Put this computer's values of [`KEEP_SETTINGS`] into the copy at `part`
/// (a key this computer never set is removed from the copy, so the default
/// shows, as it does here).
fn keep_connection_settings(live: &Path, part: &Path) -> Result<()> {
    let mut kept: Vec<(&str, Option<(String, i64)>)> = Vec::new();
    if live.exists() {
        let conn = Connection::open_with_flags(live, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        if has_table(&conn, "settings")? {
            for key in KEEP_SETTINGS {
                let row = conn
                    .query_row(
                        "SELECT value_json, updated_ms FROM settings
                         WHERE scope = 'system' AND owner = '' AND key = ?1",
                        [key],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )
                    .optional()?;
                kept.push((key, row));
            }
        }
    }
    let conn = Connection::open(part)?;
    for (key, row) in kept {
        conn.execute(
            "DELETE FROM settings WHERE scope = 'system' AND owner = '' AND key = ?1",
            [key],
        )?;
        if let Some((value, at)) = row {
            conn.execute(
                "INSERT INTO settings (scope, owner, key, value_json, updated_ms)
                 VALUES ('system', '', ?1, ?2, ?3)",
                rusqlite::params![key, value, at],
            )?;
        }
    }
    Ok(())
}

/// Write the files kept in the copy to `files_dir` (the same name is the
/// same content, so one already there is left alone), then drop the tables
/// that only belong to a backup.
fn unpack_files(part: &Path, files_dir: &Path) -> Result<()> {
    let conn = Connection::open(part)?;
    conn.pragma_update(None, "journal_mode", "DELETE")?;
    if has_table(&conn, FILES_TABLE)? {
        std::fs::create_dir_all(files_dir).map_err(|e| Error::io(files_dir, e))?;
        let mut st = conn.prepare(&format!("SELECT name, data FROM {FILES_TABLE}"))?;
        let mut rows = st.query([])?;
        while let Some(r) = rows.next()? {
            let name: String = r.get(0)?;
            if !file_name_ok(&name) {
                return Err(Error::BadBackup("backup_broken"));
            }
            let path = files_dir.join(&name);
            if path.exists() {
                continue;
            }
            let data: Vec<u8> = r.get(1)?;
            let tmp = files_dir.join(format!("{}{name}", crate::files::TEMP_PREFIX));
            std::fs::write(&tmp, &data).map_err(|e| Error::io(&tmp, e))?;
            std::fs::rename(&tmp, &path).map_err(|e| Error::io(&path, e))?;
        }
    }
    conn.execute_batch(&format!(
        "DROP TABLE IF EXISTS {FILES_TABLE}; DROP TABLE IF EXISTS {META_TABLE};"
    ))?;
    Ok(())
}

fn rename(from: &Path, to: &Path) -> Result<()> {
    std::fs::rename(from, to).map_err(|e| Error::io(to, e))
}

fn side(db: &Path, suffix: &str) -> PathBuf {
    let mut s = db.as_os_str().to_owned();
    s.push(suffix);
    PathBuf::from(s)
}

/// Swap in a restore that is ready, before the database is opened; whether
/// one was. A restore folder without its `ready` mark was cut off while it
/// was being made and is thrown away.
pub fn finish_restore(data_dir: &Path) -> Result<bool> {
    let dir = data_dir.join(RESTORE_DIR);
    if !dir.exists() {
        return Ok(false);
    }
    if !dir.join(READY).exists() {
        std::fs::remove_dir_all(&dir).map_err(|e| Error::io(&dir, e))?;
        return Ok(false);
    }
    let db = data_dir.join(DB_NAME);
    let new_db = dir.join(DB_NAME);
    if new_db.exists() {
        // the old log must never be played onto the new file
        for suffix in ["-wal", "-shm"] {
            let p = side(&db, suffix);
            if p.exists() {
                std::fs::remove_file(&p).map_err(|e| Error::io(&p, e))?;
            }
        }
    }
    let new_key = dir.join(KEY_NAME);
    if new_key.exists() {
        let key = data_dir.join(KEY_NAME);
        if key.exists() {
            // kept, so the copy taken just before the restore still opens
            rename(
                &key,
                &data_dir.join(format!("{KEY_NAME}.before-restore-{}", now_ms())),
            )?;
        }
        rename(&new_key, &key)?;
    }
    if new_db.exists() {
        rename(&new_db, &db)?;
    }
    sync_dir(data_dir)?;
    std::fs::remove_dir_all(&dir).map_err(|e| Error::io(&dir, e))?;
    Ok(true)
}
