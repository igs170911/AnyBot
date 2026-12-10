//! Giving the empty pages of the file back to the disk without stopping the
//! writer: the file is kept in `auto_vacuum = INCREMENTAL` mode, so the hourly
//! upkeep frees a few megabytes per short write between the other writes,
//! where a whole-file `VACUUM` would hold the only writer for seconds.

use std::path::Path;

use rusqlite::Connection;

use crate::error::Result;

/// The value of `PRAGMA auto_vacuum` that frees pages when asked to.
const INCREMENTAL: i64 = 2;
/// Pages freed by one write (1 MB at the default page size).
pub(crate) const BATCH_PAGES: i64 = 256;

/// Switch the file at `path` to incremental mode if it is not in it yet; whether it was
/// switched. A file made before this existed needs one `VACUUM` for that: it is done
/// here, at the start, before anything else has the file open.
pub(crate) fn make_incremental(path: &Path) -> Result<bool> {
    let conn = Connection::open(path)?;
    let mode: i64 = conn.query_row("PRAGMA auto_vacuum", [], |r| r.get(0))?;
    if mode == INCREMENTAL {
        return Ok(false);
    }
    conn.pragma_update(None, "auto_vacuum", INCREMENTAL)?;
    conn.execute_batch("VACUUM")?;
    conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))?;
    Ok(true)
}

/// Pages on the free list.
pub(crate) fn free_pages(c: &Connection) -> Result<i64> {
    Ok(c.query_row("PRAGMA freelist_count", [], |r| r.get(0))?)
}

/// Free up to [`BATCH_PAGES`] empty pages; how many went.
pub(crate) fn reclaim_batch(c: &Connection) -> Result<i64> {
    let before = free_pages(c)?;
    // one page per step of the statement: it must be stepped to the end
    let mut st = c.prepare(&format!("PRAGMA incremental_vacuum({BATCH_PAGES})"))?;
    let mut rows = st.query([])?;
    while rows.next()?.is_some() {}
    drop(rows);
    Ok(before - free_pages(c)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Db;

    fn mode(path: &Path) -> i64 {
        Connection::open(path)
            .unwrap()
            .query_row("PRAGMA auto_vacuum", [], |r| r.get(0))
            .unwrap()
    }

    #[tokio::test]
    async fn an_old_file_is_switched_once_at_open_and_keeps_its_rows() {
        let dir = crate::test_support::temp_dir("space-switch");
        let db = Db::open(&dir).unwrap();
        assert_eq!(
            mode(db.path()),
            INCREMENTAL,
            "a new file starts incremental"
        );
        let path = db.path().to_path_buf();
        db.append(crate::NewEvent::new(
            "memory.changed",
            "system",
            "{}".to_owned(),
        ))
        .await
        .unwrap();
        drop(db);
        // as a file from before this change: no incremental mode
        let c = Connection::open(&path).unwrap();
        c.execute_batch("PRAGMA auto_vacuum = 0; VACUUM;").unwrap();
        drop(c);
        assert_eq!(mode(&path), 0);
        let db = Db::open(&dir).unwrap();
        assert_eq!(mode(db.path()), INCREMENTAL);
        assert_eq!(db.tail_seq().await.unwrap(), 1);
        assert!(
            !make_incremental(db.path()).unwrap(),
            "already switched: nothing to do"
        );
    }
}
