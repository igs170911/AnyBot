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

/// The latest message of a Bot, for the compact Bot list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BotActivity {
    /// The Bot.
    pub bot_id: i64,
    /// When it happened, milliseconds since the Unix epoch.
    pub at_ms: i64,
    /// First line of the message text; may be empty.
    pub line: String,
}

/// The threads a scheduled workflow's runs worked in: a workflow with a
/// row in the background job table is a scheduled one.
const SCHEDULED_THREADS: &str = "SELECT s.thread_id FROM flow_steps s
     JOIN flow_runs r ON r.id = s.run_id
     JOIN jobs j ON j.kind = 'flow' AND j.ref_id = r.flow_id
     WHERE s.thread_id IS NOT NULL";

/// What a message or reply shows as its line: of a reply, the answer after its last step
/// (`final`), not what the Bot said on the way; all of the text when the rules changed it.
fn shown_text(v: &serde_json::Value) -> String {
    let get = |k: &str| {
        v.get(k)
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
    };
    let last = get("final");
    if !last.trim().is_empty() && v.get("original").is_none() {
        last.to_owned()
    } else {
        get("text").to_owned()
    }
}

impl Db {
    /// The latest message (yours or the reply) of every Bot that has one.
    pub async fn bot_activity(&self) -> Result<Vec<BotActivity>> {
        self.read(|conn| {
            let mut stmt = conn.prepare_cached(
                "SELECT t.bot_id, e.at_ms, e.body FROM events e JOIN threads t ON t.id = e.thread_id
                 WHERE e.seq IN (
                     SELECT MAX(e2.seq) FROM events e2 JOIN threads t2 ON t2.id = e2.thread_id
                     WHERE e2.kind IN ('chat.user', 'text.done', 'chat.imported') AND t2.deleted_ms IS NULL
                     GROUP BY t2.bot_id)",
            )?;
            let rows = stmt.query_map([], |r| {
                let body: String = r.get(2)?;
                let text = serde_json::from_str::<serde_json::Value>(&body)
                    .map(|v| shown_text(&v))
                    .unwrap_or_default();
                Ok(BotActivity {
                    bot_id: r.get(0)?,
                    at_ms: r.get(1)?,
                    // the first line with words: a reply may start with blank lines
                    line: text
                        .lines()
                        .map(str::trim)
                        .find(|l| !l.is_empty())
                        .unwrap_or_default()
                        .to_owned(),
                })
            })?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }

    /// Ids of the Bots that have a live thread with a reply `device` has not read.
    pub async fn bots_with_unread(&self, device: &str) -> Result<Vec<i64>> {
        let device = device.to_owned();
        self.read(move |conn| {
            let mut stmt = conn.prepare_cached(
                "SELECT DISTINCT t.bot_id FROM threads t
                 WHERE t.deleted_ms IS NULL AND t.archived_ms IS NULL AND EXISTS(
                     SELECT 1 FROM events e
                     WHERE e.thread_id = t.id AND e.kind = 'text.done' AND e.seq > MAX(
                         COALESCE((SELECT d.read_floor_seq FROM devices d WHERE d.id = ?1), 0),
                         COALESCE((SELECT r.last_read_seq FROM thread_reads r
                                   WHERE r.device_id = ?1 AND r.thread_id = t.id), 0)))",
            )?;
            let rows = stmt.query_map(params![device], |r| r.get::<_, i64>(0))?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }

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
        self.list_threads_in(bot_id, archived, None, before, limit, device)
            .await
    }

    /// [`Db::list_threads`], also picking by `scheduled`: only the threads a
    /// scheduled workflow started (`Some(true)`), none of them
    /// (`Some(false)`), or both (`None`) — wiki 17 FR-sch-5.
    pub async fn list_threads_in(
        &self,
        bot_id: i64,
        archived: bool,
        scheduled: Option<bool>,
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
                     WHERE e.thread_id = t.id AND e.kind = 'text.done' AND e.seq > MAX(
                         COALESCE((SELECT d.read_floor_seq FROM devices d WHERE d.id = ?1), 0),
                         COALESCE((SELECT r.last_read_seq FROM thread_reads r
                                   WHERE r.device_id = ?1 AND r.thread_id = t.id), 0)))
                 FROM threads t
                 WHERE t.bot_id = ?2 AND t.deleted_ms IS NULL
                   AND (t.archived_ms IS NOT NULL) = ?3
                   AND (?4 IS NULL OR t.updated_ms < ?4 OR (t.updated_ms = ?4 AND t.id < ?5))
                   AND (?7 IS NULL OR (t.id IN ({SCHEDULED_THREADS})) = ?7)
                 ORDER BY t.updated_ms DESC, t.id DESC LIMIT ?6"
            ))?;
            let (ms, id) = before.unzip();
            let rows = stmt.query_map(
                params![device, bot_id, archived, ms, id, limit, scheduled],
                |r| {
                    Ok(ThreadRow {
                        thread: thread_row(r)?,
                        unread: r.get(10)?,
                    })
                },
            )?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }

    /// The ids of every thread of the Bot that is not deleted (archived ones
    /// too): what stopping or deleting a Bot has to reach.
    pub async fn bot_thread_ids(&self, bot_id: i64) -> Result<Vec<i64>> {
        self.read(move |conn| {
            let mut stmt = conn.prepare_cached(
                "SELECT id FROM threads WHERE bot_id = ?1 AND deleted_ms IS NULL ORDER BY id",
            )?;
            let rows = stmt.query_map([bot_id], |r| r.get::<_, i64>(0))?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }

    /// How far `device` has read the thread: the later of the device's own
    /// floor (what was there when it logged in) and its mark for the thread.
    pub async fn read_mark(&self, device: &str, thread_id: i64) -> Result<u64> {
        let device = device.to_owned();
        self.read(move |conn| {
            let n: i64 = conn.query_row(
                "SELECT MAX(
                     COALESCE((SELECT d.read_floor_seq FROM devices d WHERE d.id = ?1), 0),
                     COALESCE((SELECT r.last_read_seq FROM thread_reads r
                               WHERE r.device_id = ?1 AND r.thread_id = ?2), 0))",
                params![device, thread_id],
                |r| r.get(0),
            )?;
            Ok(u64::try_from(n).unwrap_or(0))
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

#[cfg(test)]
#[path = "list_tests.rs"]
mod tests;
