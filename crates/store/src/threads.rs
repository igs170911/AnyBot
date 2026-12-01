//! Threads (one conversation of a Bot) and reading their events back.

#[cfg(test)]
mod tests;

use rusqlite::{OptionalExtension, Row, params};

use crate::error::Result;
use crate::events::{COLUMNS, from_row};
use crate::settings::now_ms;
use crate::{Db, Event};

/// A conversation of one Bot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Thread {
    /// Row id.
    pub id: i64,
    /// The Bot it belongs to.
    pub bot_id: i64,
    /// Title; empty until one is given.
    pub title: String,
    /// Creation time, milliseconds since the Unix epoch.
    pub created_ms: i64,
    /// Last activity, milliseconds since the Unix epoch.
    pub updated_ms: i64,
    /// When it was archived, if it was.
    pub archived_ms: Option<i64>,
}

const THREAD_COLUMNS: &str = "id, bot_id, title, created_ms, updated_ms, archived_ms";

fn thread_row(r: &Row<'_>) -> rusqlite::Result<Thread> {
    Ok(Thread {
        id: r.get(0)?,
        bot_id: r.get(1)?,
        title: r.get(2)?,
        created_ms: r.get(3)?,
        updated_ms: r.get(4)?,
        archived_ms: r.get(5)?,
    })
}

fn to_seq(n: i64) -> u64 {
    u64::try_from(n).unwrap_or(0)
}

/// A seq as SQLite stores it; too-large values mean "no limit".
fn from_seq(n: u64) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

impl Db {
    /// The Bot's thread, created on first access. `None` if there is no
    /// such Bot.
    pub async fn thread_for_bot(&self, bot_id: i64) -> Result<Option<Thread>> {
        self.write(move |conn| {
            let known = conn
                .query_row("SELECT 1 FROM bots WHERE id = ?1", [bot_id], |_| Ok(()))
                .optional()?;
            if known.is_none() {
                return Ok(None);
            }
            let sql = format!(
                "SELECT {THREAD_COLUMNS} FROM threads WHERE bot_id = ?1 AND archived_ms IS NULL ORDER BY id LIMIT 1"
            );
            if let Some(t) = conn.query_row(&sql, [bot_id], thread_row).optional()? {
                return Ok(Some(t));
            }
            let now = now_ms();
            conn.execute(
                "INSERT INTO threads (bot_id, created_ms, updated_ms) VALUES (?1, ?2, ?2)",
                params![bot_id, now],
            )?;
            let id = conn.last_insert_rowid();
            Ok(conn
                .query_row(
                    &format!("SELECT {THREAD_COLUMNS} FROM threads WHERE id = ?1"),
                    [id],
                    thread_row,
                )
                .optional()?)
        })
        .await
    }

    /// One thread.
    pub async fn get_thread(&self, id: i64) -> Result<Option<Thread>> {
        self.read(move |conn| {
            Ok(conn
                .query_row(
                    &format!("SELECT {THREAD_COLUMNS} FROM threads WHERE id = ?1"),
                    [id],
                    thread_row,
                )
                .optional()?)
        })
        .await
    }

    /// Record activity on a thread.
    pub async fn touch_thread(&self, id: i64) -> Result<()> {
        self.write(move |conn| {
            conn.execute(
                "UPDATE threads SET updated_ms = ?1 WHERE id = ?2",
                params![now_ms(), id],
            )?;
            Ok(())
        })
        .await
    }

    /// Events of a thread without the text deltas, with `seq < before`,
    /// newest first, at most `limit`.
    pub async fn thread_page(&self, thread_id: i64, before: u64, limit: u32) -> Result<Vec<Event>> {
        self.read(move |conn| {
            let mut stmt = conn.prepare_cached(&format!(
                "SELECT {COLUMNS} FROM events
                 WHERE thread_id = ?1 AND seq < ?2 AND kind != 'text.delta'
                 ORDER BY seq DESC LIMIT ?3"
            ))?;
            let rows = stmt.query_map(params![thread_id, from_seq(before), limit], from_row)?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }

    /// All events of a thread without the text deltas, oldest first.
    pub async fn thread_history(&self, thread_id: i64) -> Result<Vec<Event>> {
        self.read(move |conn| {
            let mut stmt = conn.prepare_cached(&format!(
                "SELECT {COLUMNS} FROM events
                 WHERE thread_id = ?1 AND kind != 'text.delta' ORDER BY seq"
            ))?;
            let rows = stmt.query_map([thread_id], from_row)?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }

    /// The interjection events of a thread, oldest first.
    pub async fn thread_interjections(&self, thread_id: i64) -> Result<Vec<Event>> {
        self.read(move |conn| {
            let mut stmt = conn.prepare_cached(&format!(
                "SELECT {COLUMNS} FROM events
                 WHERE thread_id = ?1 AND kind LIKE 'interject.%' ORDER BY seq"
            ))?;
            let rows = stmt.query_map([thread_id], from_row)?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }

    /// The text deltas of one turn with `seq <= upto`, oldest first.
    pub async fn turn_deltas(&self, thread_id: i64, turn_id: i64, upto: u64) -> Result<Vec<Event>> {
        self.read(move |conn| {
            let mut stmt = conn.prepare_cached(&format!(
                "SELECT {COLUMNS} FROM events
                 WHERE thread_id = ?1 AND turn_id = ?2 AND kind = 'text.delta' AND seq <= ?3
                 ORDER BY seq"
            ))?;
            let rows = stmt.query_map(params![thread_id, turn_id, from_seq(upto)], from_row)?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }

    /// Seq of the newest event of a thread; 0 if it has none.
    pub async fn thread_last_seq(&self, thread_id: i64) -> Result<u64> {
        self.read(move |conn| {
            let n: i64 = conn.query_row(
                "SELECT COALESCE(MAX(seq), 0) FROM events WHERE thread_id = ?1",
                [thread_id],
                |r| r.get(0),
            )?;
            Ok(to_seq(n))
        })
        .await
    }

    /// The id the next turn of the thread should use.
    pub async fn next_turn_id(&self, thread_id: i64) -> Result<i64> {
        self.read(move |conn| {
            Ok(conn.query_row(
                "SELECT COALESCE(MAX(turn_id), 0) + 1 FROM events WHERE thread_id = ?1",
                [thread_id],
                |r| r.get(0),
            )?)
        })
        .await
    }
}
