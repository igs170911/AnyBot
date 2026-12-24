//! Listing tasks: the page of all Bots' tasks, newest page by page.

use rusqlite::{OptionalExtension, Row, params_from_iter};

use super::{STUCK_MS, cost, find};
use crate::Db;
use crate::error::Result;
use crate::settings::now_ms;
use crate::threads::like_pattern;

/// What to leave out of the list.
#[derive(Debug, Clone, Default)]
pub struct TaskFilter {
    /// Only this Bot's tasks.
    pub bot_id: Option<i64>,
    /// Only tasks in this status.
    pub status: Option<String>,
    /// Only tasks started at or after this time (milliseconds since the epoch).
    pub from_ms: Option<i64>,
    /// Only tasks started before this time.
    pub to_ms: Option<i64>,
    /// Only tasks where this text appears in the message or in any event of the task.
    pub query: Option<String>,
    /// The `(rank, id)` of the last row of the previous page.
    pub after: Option<(i64, i64)>,
}

/// One task as the list shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct TaskRow {
    /// Seq of the message that started it.
    pub id: i64,
    /// The Bot it was asked of.
    pub bot_id: i64,
    /// The conversation.
    pub thread_id: i64,
    /// The start of the message.
    pub text: String,
    /// When it started.
    pub started_ms: i64,
    /// The newest event of it.
    pub last_ms: i64,
    /// When it ended, if it has.
    pub ended_ms: Option<i64>,
    /// `running`, `waiting`, `done`, `failed`, `stopped` or `interrupted`.
    pub status: String,
    /// Running with no event for a long time.
    pub stuck: bool,
    /// Sort rank of the status (0 waiting, 1 running, 2 the rest).
    pub rank: i64,
    /// Tool calls.
    pub steps: i64,
    /// Calls that read something.
    pub reads: i64,
    /// Calls that changed something.
    pub writes: i64,
    /// Calls that ran something.
    pub runs: i64,
    /// Calls that sent something out.
    pub sends: i64,
    /// Calls that failed.
    pub failed: i64,
    /// Input tokens.
    pub input: i64,
    /// Output tokens.
    pub output: i64,
    /// What it cost, if the service has a price.
    pub cost: Option<f64>,
    /// The model that answered last.
    pub model: Option<String>,
}

/// The `LIKE` pattern of an event's body that holds `q`: bodies are JSON, where a backslash or a
/// quote in a text is written with a backslash before it.
pub(crate) fn in_json(q: &str) -> String {
    let written = serde_json::Value::from(q).to_string();
    let inner = written.strip_prefix('"').and_then(|w| w.strip_suffix('"'));
    like_pattern(inner.unwrap_or(q))
}

pub(super) fn select() -> String {
    format!(
        "SELECT t.id, t.bot_id, t.thread_id, t.text, t.started_ms, t.last_ms, t.ended_ms,
       t.status, t.rank, t.steps, t.reads, t.writes, t.runs, t.sends, t.failed, t.input, t.output,
       {cost}, t.model
     FROM tasks t {join}",
        cost = cost::sql("t", ["p.price_in", "p.price_out"]),
        join = cost::join("t"),
    )
}

pub(super) fn from_row(r: &Row<'_>) -> rusqlite::Result<TaskRow> {
    let status: String = r.get(7)?;
    let last_ms: i64 = r.get(5)?;
    Ok(TaskRow {
        id: r.get(0)?,
        bot_id: r.get(1)?,
        thread_id: r.get(2)?,
        text: r.get(3)?,
        started_ms: r.get(4)?,
        last_ms,
        ended_ms: r.get(6)?,
        stuck: status == "running" && now_ms() - last_ms > STUCK_MS,
        status,
        rank: r.get(8)?,
        steps: r.get(9)?,
        reads: r.get(10)?,
        writes: r.get(11)?,
        runs: r.get(12)?,
        sends: r.get(13)?,
        failed: r.get(14)?,
        input: r.get(15)?,
        output: r.get(16)?,
        cost: r.get(17)?,
        model: r.get(18)?,
    })
}

impl Db {
    /// Tasks of every Bot: the ones waiting for you first, then running,
    /// then the rest, newest first; at most `limit` after `filter.after`.
    pub async fn list_tasks(&self, f: TaskFilter, limit: u32) -> Result<Vec<TaskRow>> {
        self.read(move |conn| {
            let n = limit as usize;
            if let Some(q) = f.query.as_deref().filter(|q| !q.is_empty()) {
                let mut stmt = conn.prepare_cached(&format!("{} WHERE t.id = ?1", select()))?;
                let mut rows = Vec::new();
                for id in find::ids(conn, &f, q, n)? {
                    rows.extend(stmt.query_row([id], from_row).optional()?);
                }
                return Ok(rows);
            }
            let (cond, args) = find::conditions(&f);
            let sql = format!(
                "{} WHERE 1 = 1{cond} ORDER BY t.rank, t.id DESC LIMIT {n}",
                select()
            );
            let mut stmt = conn.prepare_cached(&sql)?;
            let rows = stmt.query_map(params_from_iter(args), from_row)?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }

    /// The Bot's threads with a card waiting for you (an approval, a question,
    /// the step limit or being stuck): 「等你」 in the thread list (FR-thr-5).
    pub async fn threads_waiting(&self, bot_id: i64) -> Result<Vec<i64>> {
        self.read(move |conn| {
            let mut stmt = conn.prepare_cached(
                "SELECT DISTINCT thread_id FROM tasks WHERE rank = 0 AND bot_id = ?1",
            )?;
            let rows = stmt.query_map([bot_id], |r| r.get::<_, i64>(0))?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }

    /// One task.
    pub async fn get_task(&self, id: i64) -> Result<Option<TaskRow>> {
        self.read(move |conn| {
            Ok(conn
                .query_row(&format!("{} WHERE t.id = ?1", select()), [id], from_row)
                .optional()?)
        })
        .await
    }
}

#[cfg(test)]
#[path = "list_tests.rs"]
mod tests;
