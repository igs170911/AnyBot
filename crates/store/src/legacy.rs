//! Reading the old version's `memory.db` (wiki 22): never in place, always from a copy, so the old folder is not touched.

use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags};

use crate::error::{Error, Result};

/// One memory of the old version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OldMemoryRow {
    /// Old Bot id; 0 is 「關於你」, shared by every Bot.
    pub bot: i64,
    /// What was remembered.
    pub text: String,
    /// `fact`, `event` or `rollup`.
    pub kind: String,
    /// When (ms).
    pub created_ms: i64,
}

/// Copy `src` (and its `-wal`, which may hold the newest rows) into `work`
/// and read the memories that are neither in the trash nor replaced. The
/// old file is only read; the copy is removed afterwards.
pub fn read_old_memories(src: &Path, work: &Path) -> Result<Vec<OldMemoryRow>> {
    std::fs::create_dir_all(work).map_err(|e| Error::io(work, e))?;
    let copy = work.join("memory.db");
    let sides = [("", copy.clone()), ("-wal", side(&copy, "-wal"))];
    for (suffix, to) in &sides {
        let from = side(src, suffix);
        if from.exists() {
            std::fs::copy(&from, to).map_err(|e| Error::io(&from, e))?;
        }
    }
    let rows = read_copy(&copy);
    for p in [copy.clone(), side(&copy, "-wal"), side(&copy, "-shm")] {
        let _ = std::fs::remove_file(p);
    }
    rows
}

fn side(p: &Path, suffix: &str) -> PathBuf {
    let mut s = p.as_os_str().to_owned();
    s.push(suffix);
    PathBuf::from(s)
}

fn read_copy(copy: &Path) -> Result<Vec<OldMemoryRow>> {
    let conn = Connection::open_with_flags(copy, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    let cols = columns(&conn)?;
    if cols.is_empty() {
        return Ok(Vec::new());
    }
    let has = |c: &str| cols.iter().any(|x| x == c);
    let mut wheres = Vec::new();
    if has("deleted") {
        wheres.push("COALESCE(deleted, 0) = 0");
    }
    if has("superseded_by") {
        wheres.push("superseded_by IS NULL");
    }
    let kind = if has("kind") { "kind" } else { "'fact'" };
    let filter = if wheres.is_empty() {
        String::new()
    } else {
        format!("WHERE {}", wheres.join(" AND "))
    };
    let sql =
        format!("SELECT bot, text, {kind}, created FROM memories {filter} ORDER BY created, id");
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map([], |r| {
        Ok(OldMemoryRow {
            bot: r.get(0)?,
            text: r.get(1)?,
            kind: r.get(2)?,
            created_ms: r.get(3)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
}

/// The columns of `memories`; empty when the old file has no such table.
fn columns(conn: &Connection) -> Result<Vec<String>> {
    let mut stmt = conn.prepare("SELECT name FROM pragma_table_info('memories')")?;
    let names = stmt.query_map([], |r| r.get::<_, String>(0))?;
    Ok(names.collect::<rusqlite::Result<Vec<_>>>()?)
}

/// Write an old-format `memory.db` with these rows (`deleted` > 0 puts a
/// row in the old trash), for the tests of the importer.
#[cfg(any(test, feature = "test-support"))]
pub fn write_old_memory_db(path: &Path, rows: &[(i64, &str, &str, i64, i64)]) -> Result<()> {
    let conn = Connection::open(path)?;
    conn.execute_batch(
        "PRAGMA journal_mode = WAL;
         CREATE TABLE memories(id INTEGER PRIMARY KEY, bot INTEGER NOT NULL, text TEXT NOT NULL,
           kind TEXT NOT NULL DEFAULT 'fact', created INTEGER NOT NULL, vec BLOB,
           pinned INTEGER NOT NULL DEFAULT 0, deleted INTEGER NOT NULL DEFAULT 0,
           superseded_by INTEGER, UNIQUE(bot, text));",
    )?;
    for (bot, text, kind, created, deleted) in rows {
        conn.execute(
            "INSERT INTO memories (bot, text, kind, created, deleted) VALUES (?1, ?2, ?3, ?4, ?5)",
            rusqlite::params![bot, text, kind, created, deleted],
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_live_rows_from_a_copy_and_leaves_the_file_alone() {
        let dir = crate::scratch::dir("legacy", "mem");
        let src = dir.join("memory.db");
        write_old_memory_db(
            &src,
            &[
                (1, "likes tea", "fact", 1_700_000_000_000, 0),
                (0, "name is Dan", "fact", 1_700_000_000_001, 0),
                (1, "old thing", "fact", 1_700_000_000_002, 1_700_000_100_000),
            ],
        )
        .unwrap();
        let before: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name())
            .collect();
        let bytes = std::fs::read(&src).unwrap();
        let rows = read_old_memories(&src, &dir.join("work")).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!((rows[0].bot, rows[0].text.as_str()), (1, "likes tea"));
        assert_eq!(rows[1].bot, 0);
        assert_eq!(std::fs::read(&src).unwrap(), bytes);
        let after: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name())
            .filter(|n| n != "work")
            .collect();
        assert_eq!(before.len(), after.len());
        assert_eq!(std::fs::read_dir(dir.join("work")).unwrap().count(), 0);
    }

    #[test]
    fn a_file_without_the_table_has_no_memories() {
        let dir = crate::scratch::dir("legacy", "empty");
        let src = dir.join("memory.db");
        Connection::open(&src)
            .unwrap()
            .execute_batch("CREATE TABLE meta(k TEXT);")
            .unwrap();
        assert!(read_old_memories(&src, &dir.join("w")).unwrap().is_empty());
    }
}
