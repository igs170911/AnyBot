//! Listing files: filtered, page by page, newest first.

use rusqlite::types::Value as Sql;
use rusqlite::{OptionalExtension, Row, params_from_iter};

use crate::Db;
use crate::error::Result;

/// What to leave out of the list.
#[derive(Debug, Clone, Default)]
pub struct FileFilter {
    /// One of the kinds (`image`, `doc`, …).
    pub kind: Option<String>,
    /// Only this Bot's files.
    pub bot_id: Option<i64>,
    /// Only this conversation's files.
    pub thread_id: Option<i64>,
    /// `out` (sent by a Bot) or `in` (attached by you).
    pub dir: Option<String>,
    /// Added at or after this time.
    pub from_ms: Option<i64>,
    /// Added before this time.
    pub to_ms: Option<i64>,
    /// Name contains this text.
    pub query: Option<String>,
    /// `n` of the last row of the previous page.
    pub after: Option<i64>,
}

/// One file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileRow {
    /// Position in the table; larger is newer.
    pub n: i64,
    /// The random id in addresses.
    pub id: String,
    /// Name of the bytes under `files/`.
    pub blob: String,
    /// SHA-256 of the bytes, hex; empty if not known.
    pub sha256: String,
    /// The name shown.
    pub name: String,
    /// Size in bytes.
    pub bytes: i64,
    /// Media type.
    pub mime: String,
    /// `image`, `doc`, `sheet`, `code`, `media` or `other`.
    pub kind: String,
    /// `out` or `in`.
    pub dir: String,
    /// The Bot.
    pub bot_id: i64,
    /// The conversation.
    pub thread_id: Option<i64>,
    /// The machine it came from.
    pub machine: String,
    /// When it was added.
    pub created_ms: i64,
    /// Whether a device has opened or downloaded it.
    pub viewed: bool,
}

/// Space the files take.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileUsage {
    /// Bytes on disk (each content once).
    pub bytes: i64,
    /// Files listed.
    pub files: i64,
    /// The biggest files: `(name, bytes)`.
    pub biggest: Vec<(String, i64)>,
}

const COLUMNS: &str = "f.n, f.id, f.blob, f.sha256, f.name, f.bytes, f.mime, f.kind, f.dir, f.bot_id,
    f.thread_id, f.machine, f.created_ms, EXISTS (SELECT 1 FROM file_views v WHERE v.file_id = f.id)";

fn from_row(r: &Row<'_>) -> rusqlite::Result<FileRow> {
    Ok(FileRow {
        n: r.get(0)?,
        id: r.get(1)?,
        blob: r.get(2)?,
        sha256: r.get(3)?,
        name: r.get(4)?,
        bytes: r.get(5)?,
        mime: r.get(6)?,
        kind: r.get(7)?,
        dir: r.get(8)?,
        bot_id: r.get(9)?,
        thread_id: r.get(10)?,
        machine: r.get(11)?,
        created_ms: r.get(12)?,
        viewed: r.get(13)?,
    })
}

impl Db {
    /// Files, newest first, at most `limit` after `filter.after`.
    pub async fn list_files(&self, f: FileFilter, limit: u32) -> Result<Vec<FileRow>> {
        self.read(move |conn| {
            let mut sql = format!("SELECT {COLUMNS} FROM files f WHERE 1 = 1");
            let mut args: Vec<Sql> = Vec::new();
            let mut and = |clause: &str, v: Sql| {
                args.push(v);
                let at = format!("?{}", args.len());
                sql.push_str(&format!(" AND {}", clause.replace('?', &at)));
            };
            if let Some(k) = f.kind {
                and("f.kind = ?", k.into());
            }
            if let Some(b) = f.bot_id {
                and("f.bot_id = ?", b.into());
            }
            if let Some(t) = f.thread_id {
                and("f.thread_id = ?", t.into());
            }
            if let Some(d) = f.dir {
                and("f.dir = ?", d.into());
            }
            if let Some(n) = f.from_ms {
                and("f.created_ms >= ?", n.into());
            }
            if let Some(n) = f.to_ms {
                and("f.created_ms < ?", n.into());
            }
            if let Some(q) = f.query.filter(|q| !q.is_empty()) {
                let like = format!("%{}%", q.replace('%', "\\%").replace('_', "\\_"));
                and("f.name LIKE ? ESCAPE '\\'", like.into());
            }
            if let Some(n) = f.after {
                and("f.n < ?", n.into());
            }
            args.push(i64::from(limit).into());
            sql.push_str(&format!(" ORDER BY f.n DESC LIMIT ?{}", args.len()));
            let mut stmt = conn.prepare_cached(&sql)?;
            let rows = stmt.query_map(params_from_iter(args), from_row)?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }

    /// One file by its id.
    pub async fn get_file(&self, id: &str) -> Result<Option<FileRow>> {
        let id = id.to_owned();
        self.read(move |conn| {
            Ok(conn
                .query_row(
                    &format!("SELECT {COLUMNS} FROM files f WHERE f.id = ?1"),
                    [id],
                    from_row,
                )
                .optional()?)
        })
        .await
    }

    /// Which devices opened a file and when: `(device name, at_ms)`.
    pub async fn file_views(&self, id: &str) -> Result<Vec<(String, i64)>> {
        let id = id.to_owned();
        self.read(move |conn| {
            let mut stmt = conn.prepare_cached(
                "SELECT COALESCE(d.name, v.device), v.at_ms FROM file_views v
                 LEFT JOIN devices d ON d.id = v.device WHERE v.file_id = ?1 ORDER BY v.at_ms",
            )?;
            let rows = stmt.query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }

    /// How much space the files take and which are the biggest.
    pub async fn files_usage(&self) -> Result<FileUsage> {
        self.read(|conn| {
            let (bytes, files): (i64, i64) = conn.query_row(
                "SELECT COALESCE(SUM(b), 0), (SELECT COUNT(*) FROM files)
                 FROM (SELECT MAX(bytes) AS b FROM files GROUP BY blob)",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            let mut stmt = conn.prepare_cached(
                "SELECT name, bytes FROM files ORDER BY bytes DESC, n DESC LIMIT 5",
            )?;
            let biggest = stmt
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(FileUsage {
                bytes,
                files,
                biggest,
            })
        })
        .await
    }
}

#[cfg(test)]
#[path = "list_tests.rs"]
mod tests;
