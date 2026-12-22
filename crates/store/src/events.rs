//! The event table: append and read back.

#[cfg(test)]
mod tests;

use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OptionalExtension, Row, Transaction, params};

use crate::Db;
use crate::error::Result;

/// Format version written into `v` for an event whose kind is not
/// registered (only in tests of the store itself; see [`anybot_core::EVENTS`]).
pub const EVENT_FORMAT: u32 = 1;

/// An event about to be stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewEvent {
    /// Bot the event belongs to, if any.
    pub bot_id: Option<i64>,
    /// Thread the event belongs to, if any.
    pub thread_id: Option<i64>,
    /// Turn within the thread, if any.
    pub turn_id: Option<i64>,
    /// Step within the turn, if any.
    pub step: Option<i64>,
    /// What happened, e.g. `message`.
    pub kind: String,
    /// Who caused it, e.g. `user` or `bot`.
    pub actor: String,
    /// JSON text with the details.
    pub body: String,
    /// Format version of `body`.
    pub v: u32,
    /// Caller-chosen id; appending the same id twice stores one event.
    pub client_id: Option<String>,
}

impl NewEvent {
    /// An event with only the required fields; `v` is the kind's version
    /// in [`anybot_core::EVENTS`].
    pub fn new(kind: impl Into<String>, actor: impl Into<String>, body: impl Into<String>) -> Self {
        let kind = kind.into();
        let v = anybot_core::event_def(&kind).map_or(EVENT_FORMAT, |d| d.version);
        Self {
            bot_id: None,
            thread_id: None,
            turn_id: None,
            step: None,
            kind,
            actor: actor.into(),
            body: body.into(),
            v,
            client_id: None,
        }
    }
}

/// A stored event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    /// Position in the log, strictly increasing.
    pub seq: u64,
    /// Time of append, milliseconds since the Unix epoch.
    pub at_ms: i64,
    /// The stored fields.
    pub data: NewEvent,
}

pub(crate) fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

/// Column list matching [`from_row`].
pub(crate) const COLUMNS: &str =
    "seq, at_ms, bot_id, thread_id, turn_id, step, kind, actor, body, v, client_id";

/// Returns the seq and whether a new row was written.
pub(crate) fn insert(conn: &mut Connection, e: &NewEvent) -> Result<(u64, bool)> {
    let tx = conn.transaction()?;
    let out = insert_in(&tx, e)?;
    tx.commit()?;
    Ok(out)
}

/// Insert inside a transaction the caller commits.
pub(crate) fn insert_in(tx: &Transaction<'_>, e: &NewEvent) -> Result<(u64, bool)> {
    // Debug builds (tests, e2e, `make run`) refuse a kind or body that is not
    // registered, so a new event cannot slip past the list (NFR-act-7).
    if cfg!(debug_assertions) {
        anybot_core::check_event(&e.kind, &e.body)?;
    }
    if let Some(cid) = &e.client_id {
        let found: Option<i64> = tx
            .query_row("SELECT seq FROM events WHERE client_id = ?1", [cid], |r| {
                r.get(0)
            })
            .optional()?;
        if let Some(seq) = found {
            return Ok((u64::try_from(seq).unwrap_or(0), false));
        }
    }
    let now = now_ms();
    let body = crate::pack::stored(&e.kind, &e.body);
    let packed = matches!(body, crate::pack::Stored::Packed(_));
    tx.execute(
        "INSERT INTO events (at_ms, bot_id, thread_id, turn_id, step, kind, actor, body, v, client_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            now,
            e.bot_id,
            e.thread_id,
            e.turn_id,
            e.step,
            e.kind,
            e.actor,
            body,
            e.v,
            e.client_id
        ],
    )?;
    let seq = u64::try_from(tx.last_insert_rowid()).unwrap_or(0);
    if packed {
        crate::pack::index_packed(tx, tx.last_insert_rowid(), &e.body)?;
    }
    index_text(tx, seq, e)?;
    crate::tasks::apply(tx, seq, now, e)?;
    crate::flows::apply(tx, seq, now, e)?;
    Ok((seq, true))
}

/// Add the text of a chat message or a finished reply to the search index,
/// in the transaction of the event itself.
fn index_text(tx: &Transaction<'_>, seq: u64, e: &NewEvent) -> Result<()> {
    let (Some(thread), "chat.user" | "text.done" | "chat.imported") =
        (e.thread_id, e.kind.as_str())
    else {
        return Ok(());
    };
    let text = serde_json::from_str::<serde_json::Value>(&e.body)
        .ok()
        .and_then(|v| v.get("text").and_then(|t| t.as_str()).map(str::to_owned));
    if let Some(text) = text.filter(|t| !t.trim().is_empty()) {
        tx.execute(
            "INSERT INTO chat_fts (text, thread_id, seq) VALUES (?1, ?2, ?3)",
            params![text, thread, seq],
        )?;
    }
    Ok(())
}

pub(crate) fn from_row(r: &Row<'_>) -> rusqlite::Result<Event> {
    Ok(Event {
        seq: r.get(0)?,
        at_ms: r.get(1)?,
        data: NewEvent {
            bot_id: r.get(2)?,
            thread_id: r.get(3)?,
            turn_id: r.get(4)?,
            step: r.get(5)?,
            kind: r.get(6)?,
            actor: r.get(7)?,
            body: crate::pack::column(r, 8)?,
            v: r.get(9)?,
            client_id: r.get(10)?,
        },
    })
}

impl Db {
    /// Store an event and return its seq. A repeated `client_id` returns the
    /// seq of the event already stored.
    pub async fn append(&self, event: NewEvent) -> Result<u64> {
        Ok(self.append_if_new(event).await?.0)
    }

    /// Like [`Db::append`], and also says whether a new row was written
    /// (`false` when the `client_id` was already stored).
    pub async fn append_if_new(&self, event: NewEvent) -> Result<(u64, bool)> {
        let notify = self.inner.notify.clone();
        self.write(move |conn| {
            let (seq, inserted) = insert(conn, &event)?;
            // The transaction is committed here, so readers can already see it.
            if inserted {
                let _ = notify.send(seq);
            }
            Ok((seq, inserted))
        })
        .await
    }

    /// Write an event as an earlier version left it in the database: its kind may be one this
    /// version no longer writes, so it is not checked against [`anybot_core::EVENTS`].
    #[cfg(any(test, feature = "test-support"))]
    pub async fn append_retired(&self, e: NewEvent) -> Result<()> {
        self.write(move |conn| {
            conn.execute(
                "INSERT INTO events (at_ms, bot_id, thread_id, turn_id, kind, actor, body, v)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    now_ms(),
                    e.bot_id,
                    e.thread_id,
                    e.turn_id,
                    e.kind,
                    e.actor,
                    e.body,
                    e.v
                ],
            )?;
            Ok(())
        })
        .await
    }

    /// Receive the seq of every event appended from now on. The seq is sent
    /// only after the event is committed.
    pub fn subscribe(&self) -> tokio::sync::broadcast::Receiver<u64> {
        self.inner.notify.subscribe()
    }

    /// Seq of the newest event; 0 if there is none.
    pub async fn tail_seq(&self) -> Result<u64> {
        self.read(move |conn| {
            let n: i64 =
                conn.query_row("SELECT COALESCE(MAX(seq), 0) FROM events", [], |r| r.get(0))?;
            Ok(u64::try_from(n).unwrap_or(0))
        })
        .await
    }

    /// Events with `seq` greater than `seq`, ascending, at most `limit`.
    pub async fn read_since(&self, seq: u64, limit: u32) -> Result<Vec<Event>> {
        self.read(move |conn| {
            let mut stmt = conn.prepare_cached(
                "SELECT seq, at_ms, bot_id, thread_id, turn_id, step, kind, actor, body, v, client_id
                 FROM events WHERE seq > ?1 ORDER BY seq LIMIT ?2",
            )?;
            let rows = stmt.query_map(params![seq, limit], from_row)?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }

    /// The newest event of one of `kinds` (how the last backup or update went).
    pub async fn last_event_of(&self, kinds: &[&str]) -> Result<Option<Event>> {
        let kinds: Vec<String> = kinds.iter().map(|k| (*k).to_owned()).collect();
        self.read(move |conn| {
            let marks = vec!["?"; kinds.len()].join(", ");
            let sql = format!(
                "SELECT seq, at_ms, bot_id, thread_id, turn_id, step, kind, actor, body, v, client_id
                 FROM events WHERE kind IN ({marks}) ORDER BY seq DESC LIMIT 1"
            );
            Ok(conn
                .query_row(&sql, rusqlite::params_from_iter(kinds.iter()), from_row)
                .optional()?)
        })
        .await
    }
}
