//! Listing a Bot's threads and what each device has read.

use rusqlite::params;

use super::{THREAD_COLUMNS, Thread, thread_row};
use crate::Db;
use crate::error::Result;

/// A thread in a list, with whether a device has unread replies in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreadRow {
    /// The thread.
    pub thread: Thread,
    /// Whether it has a reply newer than the device's last read mark.
    pub unread: bool,
}

impl Db {
    /// The Bot's threads that are not deleted, most recently active first.
    /// `archived` picks the archived or the other ones. `before` is the
    /// `(updated_ms, id)` of the last row of the previous page.
    pub async fn list_threads(
        &self,
        bot_id: i64,
        archived: bool,
        before: Option<(i64, i64)>,
        limit: u32,
        device: &str,
    ) -> Result<Vec<ThreadRow>> {
        let device = device.to_owned();
        self.read(move |conn| {
            let cols = THREAD_COLUMNS
                .split(", ")
                .map(|c| format!("t.{c}"))
                .collect::<Vec<_>>()
                .join(", ");
            let mut stmt = conn.prepare_cached(&format!(
                "SELECT {cols}, EXISTS(
                     SELECT 1 FROM events e
                     WHERE e.thread_id = t.id AND e.kind = 'text.done' AND e.seq > COALESCE(
                         (SELECT r.last_read_seq FROM thread_reads r
                          WHERE r.device_id = ?1 AND r.thread_id = t.id), 0))
                 FROM threads t
                 WHERE t.bot_id = ?2 AND t.deleted_ms IS NULL
                   AND (t.archived_ms IS NOT NULL) = ?3
                   AND (?4 IS NULL OR t.updated_ms < ?4 OR (t.updated_ms = ?4 AND t.id < ?5))
                 ORDER BY t.updated_ms DESC, t.id DESC LIMIT ?6"
            ))?;
            let (ms, id) = before.unzip();
            let rows = stmt.query_map(params![device, bot_id, archived, ms, id, limit], |r| {
                Ok(ThreadRow {
                    thread: thread_row(r)?,
                    unread: r.get(10)?,
                })
            })?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }

    /// Remember that `device` has read the thread up to `seq`. A lower seq
    /// than the one already stored changes nothing.
    pub async fn mark_read(&self, device: &str, thread_id: i64, seq: u64) -> Result<()> {
        let device = device.to_owned();
        self.write(move |conn| {
            conn.execute(
                "INSERT INTO thread_reads (device_id, thread_id, last_read_seq) VALUES (?1, ?2, ?3)
                 ON CONFLICT (device_id, thread_id)
                 DO UPDATE SET last_read_seq = MAX(last_read_seq, excluded.last_read_seq)",
                params![device, thread_id, seq],
            )?;
            Ok(())
        })
        .await
    }
}
