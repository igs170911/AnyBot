//! The files page's table: every file a Bot sent and every file the person
//! attached, the bytes kept once under `files/`.

mod kind;
mod list;
mod temp;
#[cfg(test)]
mod tests;

use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use rusqlite::{OptionalExtension, Transaction, params};
use serde_json::Value;
use sha2::{Digest, Sha256};

pub use kind::{KINDS, detect};
pub use list::{FileFilter, FileRow, FileUsage};
pub use temp::{TEMP_KEEP, TEMP_ORPHAN_KEEP, should_drop_on_turn_end, temp_keep_duration};

use crate::error::{Error, Result};
use crate::settings::now_ms;
use crate::{Db, NewEvent};

/// Lowercase hex of `bytes`.
pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// SHA-256 of `data` as hex.
pub(crate) fn sha_hex(data: &[u8]) -> String {
    hex(&Sha256::digest(data))
}

fn head_of(path: &Path) -> Vec<u8> {
    let mut buf = vec![0u8; 512];
    let n = std::fs::File::open(path)
        .and_then(|mut f| f.read(&mut buf))
        .unwrap_or(0);
    buf.truncate(n);
    buf
}

/// Add the files attached to a message of the person to the table, in the
/// transaction of the message itself. The bytes are already in `files/`.
pub(crate) fn register_attachments(
    tx: &Transaction<'_>,
    at_ms: i64,
    e: &NewEvent,
    body: &Value,
) -> Result<()> {
    let Some(list) = body.get("attachments").and_then(Value::as_array) else {
        return Ok(());
    };
    let dir = tx
        .path()
        .and_then(|p| Path::new(p).parent())
        .map(|p| p.join("files"));
    for a in list {
        let (Some(blob), Some(name)) = (
            a.get("id").and_then(Value::as_str),
            a.get("name").and_then(Value::as_str),
        ) else {
            continue;
        };
        let (sha, file): (String, String) = tx
            .query_row(
                "SELECT sha256, CASE WHEN blob = '' THEN id ELSE blob END FROM attachments WHERE id = ?1",
                [blob],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?
            .unwrap_or_else(|| (String::new(), blob.to_owned()));
        let head = dir
            .as_ref()
            .map(|d| head_of(&d.join(&file)))
            .unwrap_or_default();
        let (kind, mime) = detect(&head, name);
        tx.execute(
            "INSERT INTO files (id, blob, sha256, name, bytes, mime, kind, dir, bot_id, thread_id, created_ms)
             SELECT ?1, ?10, ?2, ?3, ?4, ?5, ?6, 'in', ?7, ?8, ?9
             WHERE NOT EXISTS (SELECT 1 FROM files WHERE id = ?1)",
            params![
                blob,
                sha,
                name,
                a.get("bytes").and_then(Value::as_i64).unwrap_or(0),
                mime,
                kind,
                e.bot_id.unwrap_or(0),
                e.thread_id,
                at_ms,
                file
            ],
        )?;
    }
    Ok(())
}

/// What is known about a file about to be added.
#[derive(Debug, Clone)]
pub struct NewFile {
    /// The name shown.
    pub name: String,
    /// The Bot that sent it.
    pub bot_id: i64,
    /// The conversation it was sent in.
    pub thread_id: Option<i64>,
    /// The machine it came from.
    pub machine: String,
}

impl Db {
    /// The folder the files live in.
    pub fn files_folder(&self) -> PathBuf {
        self.path()
            .parent()
            .map_or_else(|| PathBuf::from("files"), |p| p.join("files"))
    }

    /// Where the bytes of a file are.
    pub fn file_path(&self, f: &FileRow) -> PathBuf {
        self.files_folder().join(&f.blob)
    }

    /// Copy the file at `src` into `files/` under its SHA-256 (once, however
    /// often it is sent) and list it as sent by a Bot. The copy is written
    /// under a temporary name and renamed when whole, so a cut-off copy never
    /// stands in for the file. `remove_src` deletes `src` afterwards (a zip
    /// made for the purpose).
    pub async fn import_file(&self, src: PathBuf, f: NewFile, remove_src: bool) -> Result<FileRow> {
        self.import_with(src, f, remove_src, false).await
    }

    async fn import_with(
        &self,
        src: PathBuf,
        f: NewFile,
        remove_src: bool,
        temp: bool,
    ) -> Result<FileRow> {
        let dir = self.files_folder();
        let (sha, size, mime, kind) = {
            let (dir, src, name) = (dir.clone(), src.clone(), f.name.clone());
            tokio::task::spawn_blocking(move || copy_in(&dir, &src, &name, remove_src))
                .await
                .map_err(|_| Error::WriterGone)??
        };
        let id = random_id();
        let row = (id.clone(), sha.clone());
        self.write(move |conn| {
            conn.execute(
                "INSERT INTO files (id, blob, sha256, name, bytes, mime, kind, dir, bot_id, thread_id, machine, created_ms, temp)
                 VALUES (?1, ?2, ?2, ?3, ?4, ?5, ?6, 'out', ?7, ?8, ?9, ?10, ?11)",
                params![
                    row.0, row.1, f.name, size, mime, kind, f.bot_id, f.thread_id, f.machine,
                    now_ms(),
                    temp
                ],
            )?;
            if !temp {
                // sent on purpose: the same bytes made earlier only to be looked at stay too
                conn.execute(
                    "UPDATE files SET temp = 0 WHERE blob = ?1 AND temp = 1",
                    [&row.1],
                )?;
            }
            Ok(())
        })
        .await?;
        self.get_file(&id).await?.ok_or(Error::WriterGone)
    }

    /// Record that a device opened or downloaded a file; the first time also
    /// logs `file.viewed` so the Bot hears of it and open pages show the
    /// second tick. Returns whether it was the first time for the device.
    pub async fn record_file_view(&self, id: &str, device: &str) -> Result<bool> {
        let (id, device) = (id.to_owned(), device.to_owned());
        let notify = self.inner.notify.clone();
        self.write(move |conn| {
            let tx = conn.transaction()?;
            let n = tx.execute(
                "INSERT OR IGNORE INTO file_views (file_id, device, at_ms) VALUES (?1, ?2, ?3)",
                params![id, device, now_ms()],
            )?;
            if n == 0 {
                return Ok(false);
            }
            let info: Option<(i64, Option<i64>, String, String)> = tx
                .query_row(
                    "SELECT bot_id, thread_id, name, dir FROM files WHERE id = ?1",
                    [&id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
                )
                .optional()?;
            if let Some((bot, thread, name, dir)) = info.filter(|i| i.3 == "out") {
                let body = serde_json::json!({ "file_id": id, "name": name, "device": device, "dir": dir });
                let mut e = NewEvent::new("file.viewed", "user", body.to_string());
                e.bot_id = Some(bot);
                e.thread_id = thread;
                let (seq, _) = crate::events::insert_in(&tx, &e)?;
                tx.commit()?;
                let _ = notify.send(seq);
            } else {
                tx.commit()?;
            }
            Ok(true)
        })
        .await
    }

    /// Delete attachments nobody sent with a message within a day, and their
    /// bytes. Returns how many.
    pub async fn clean_orphan_attachments(&self) -> Result<usize> {
        let dir = self.files_folder();
        let before = now_ms() - 24 * 3_600_000;
        self.write(move |conn| {
            let mut stmt = conn.prepare(
                "SELECT id, CASE WHEN blob = '' THEN id ELSE blob END FROM attachments a
                 WHERE created_ms < ?1 AND NOT EXISTS (SELECT 1 FROM files f WHERE f.id = a.id)",
            )?;
            let rows = stmt
                .query_map([before], |r| {
                    Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            drop(stmt);
            for (id, blob) in &rows {
                conn.execute("DELETE FROM attachments WHERE id = ?1", [id])?;
                // the bytes may be shared with another attachment or a sent file
                let used: Option<i64> = conn
                    .query_row(
                        "SELECT 1 FROM attachments WHERE blob = ?1 OR id = ?1
                         UNION SELECT 1 FROM files WHERE blob = ?1 LIMIT 1",
                        [blob],
                        |r| r.get(0),
                    )
                    .optional()?;
                if used.is_none() {
                    let _ = std::fs::remove_file(dir.join(blob));
                }
            }
            clean_temp_files(&dir, std::time::Duration::from_secs(3600));
            Ok(rows.len())
        })
        .await
    }
}

fn random_id() -> String {
    let mut buf = [0u8; 16];
    // the clock and a counter are not guessable enough: use the OS source
    if let Ok(mut f) = std::fs::File::open("/dev/urandom") {
        let _ = f.read_exact(&mut buf);
    }
    hex(&buf)
}

/// Prefix of the half-written copies; a clean-up removes any that are left.
pub(crate) const TEMP_PREFIX: &str = "tmp-";

/// Hash and copy; `(sha, bytes, mime, kind)`. A copy that fails midway leaves
/// no temporary file behind.
fn copy_in(
    dir: &Path,
    src: &Path,
    name: &str,
    remove_src: bool,
) -> Result<(String, i64, String, &'static str)> {
    std::fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;
    let tmp = dir.join(format!("{TEMP_PREFIX}{}", random_id()));
    let done = copy_via(dir, src, name, remove_src, &tmp);
    if done.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    done
}

fn copy_via(
    dir: &Path,
    src: &Path,
    name: &str,
    remove_src: bool,
    tmp: &Path,
) -> Result<(String, i64, String, &'static str)> {
    let mut input = std::fs::File::open(src).map_err(|e| Error::io(src, e))?;
    let mut out = std::fs::File::create(tmp).map_err(|e| Error::io(tmp, e))?;
    let mut hash = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    let mut size = 0i64;
    let mut head: Vec<u8> = Vec::new();
    loop {
        let n = input.read(&mut buf).map_err(|e| Error::io(src, e))?;
        if n == 0 {
            break;
        }
        if head.len() < 512 {
            head.extend_from_slice(&buf[..n.min(512 - head.len())]);
        }
        hash.update(&buf[..n]);
        out.write_all(&buf[..n]).map_err(|e| Error::io(tmp, e))?;
        size += i64::try_from(n).unwrap_or(0);
    }
    out.sync_all().map_err(|e| Error::io(tmp, e))?;
    drop(out);
    let sha = hex(&hash.finalize());
    let dest = dir.join(&sha);
    if dest.exists() {
        let _ = std::fs::remove_file(tmp);
    } else {
        std::fs::rename(tmp, &dest).map_err(|e| Error::io(&dest, e))?;
    }
    if remove_src {
        let _ = std::fs::remove_file(src);
    }
    let (kind, mime) = detect(&head, name);
    Ok((sha, size, mime, kind))
}

/// Remove half-written copies (`tmp-…`) in `dir` older than `age`: a copy
/// that was cut off by a crash or a power loss. Returns how many.
pub(crate) fn clean_temp_files(dir: &Path, age: std::time::Duration) -> usize {
    let Ok(list) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut n = 0;
    for e in list.flatten() {
        let old = e
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|d| d >= age);
        if e.file_name().to_string_lossy().starts_with(TEMP_PREFIX)
            && old
            && std::fs::remove_file(e.path()).is_ok()
        {
            n += 1;
        }
    }
    n
}
