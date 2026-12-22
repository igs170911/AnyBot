//! Listing tasks: the page of all Bots' tasks, newest page by page.

use rusqlite::types::Value as Sql;
use rusqlite::{OptionalExtension, Row, params_from_iter};

use super::STUCK_MS;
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

/// The text is in the task's message, or in any event between it and the next
/// task of the thread (the text deltas, the bulky prompts and the records without words — decisions, usage numbers, markers — are left out; results kept
/// compressed are searched through `unpack_body`). `?L` is the pattern for the message, `?B` the one
/// for the bodies ([`in_json`]).
pub(crate) const MATCH_ANY: &str = "(t.text LIKE ?L ESCAPE '\\' OR EXISTS (
    SELECT 1 FROM events e
    WHERE e.thread_id = t.thread_id AND e.seq >= t.id
      AND e.seq < COALESCE((SELECT MIN(n.id) FROM tasks n
                            WHERE n.thread_id = t.thread_id AND n.id > t.id),
                           9223372036854775807)
      AND e.kind NOT IN ('text.delta', 'step.prompt', 'gate.decided', 'model.call',
                          'tool.started', 'presentation.decided')
      AND CASE WHEN typeof(e.body) = 'blob' THEN unpack_body(e.body) ELSE e.body END
          LIKE ?B ESCAPE '\\'))";

/// [`MATCH_ANY`] with the events found through `event_search` (`?M` the pieces the body
/// must hold): only the events that hold every piece are read, and each is the event of
/// the task with the newest start at or before it in its thread, which is what [`MATCH_ANY`] asks.
const MATCH_FOUND: &str = "(t.text LIKE ?L ESCAPE '\\' OR t.id IN (
    SELECT (SELECT MAX(n.id) FROM tasks n WHERE n.thread_id = e.thread_id AND n.id <= e.seq)
    FROM event_search f JOIN events e ON e.seq = f.rowid
    WHERE event_search MATCH ?M
      AND e.kind NOT IN ('text.delta', 'step.prompt', 'gate.decided', 'model.call',
                          'tool.started', 'presentation.decided')
      AND CASE WHEN typeof(e.body) = 'blob' THEN unpack_body(e.body) ELSE e.body END
          LIKE ?B ESCAPE '\\'))";

/// The `LIKE` pattern of an event's body that holds `q`: bodies are JSON, where a backslash or a
/// quote in a text is written with a backslash before it.
pub(crate) fn in_json(q: &str) -> String {
    let written = serde_json::Value::from(q).to_string();
    let inner = written.strip_prefix('"').and_then(|w| w.strip_suffix('"'));
    like_pattern(inner.unwrap_or(q))
}

/// Most pieces asked of the index: a few already leave few events to read.
const MOST_PIECES: usize = 16;

/// The index query for a `LIKE` pattern (escape `\`): every three characters in a row that any
/// text it matches must hold (the parts between its wildcards), each quoted. `None` when there
/// are none, or the pattern is one the index cannot answer: then every body is read.
pub(crate) fn pieces(pattern: &str) -> Option<String> {
    let (mut parts, mut cur) = (Vec::new(), Vec::new());
    let mut chars = pattern.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => cur.push(chars.next()?),
            '%' | '_' => parts.push(std::mem::take(&mut cur)),
            c => cur.push(c),
        }
    }
    parts.push(cur);
    let mut out: Vec<String> = Vec::new();
    for w in parts.iter().flat_map(|p| p.windows(3)) {
        let piece: String = w.iter().collect();
        let quoted = format!("\"{}\"", piece.replace('"', "\"\""));
        if !out.contains(&quoted) {
            out.push(quoted);
        }
    }
    out.truncate(MOST_PIECES);
    (!out.is_empty()).then(|| out.join(" AND "))
}

pub(super) const SELECT: &str =
    "SELECT t.id, t.bot_id, t.thread_id, t.text, t.started_ms, t.last_ms, t.ended_ms,
       t.status, t.rank, t.steps, t.reads, t.writes, t.runs, t.sends, t.failed, t.input, t.output,
       CASE WHEN p.price_in IS NULL OR p.price_out IS NULL THEN NULL
            ELSE (t.input * p.price_in + t.output * p.price_out) / 1000000.0 END, t.model
     FROM tasks t LEFT JOIN provider_prices p ON p.provider_id = t.provider_id";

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
            let mut sql = format!("{SELECT} WHERE 1 = 1");
            let mut args: Vec<Sql> = Vec::new();
            let mut and = |clause: &str, v: Sql| {
                args.push(v);
                sql.push_str(&format!(
                    " AND {}",
                    clause.replace('?', &format!("?{}", args.len()))
                ));
            };
            if let Some(b) = f.bot_id {
                and("t.bot_id = ?", b.into());
            }
            if let Some(s) = f.status {
                and("t.status = ?", s.into());
            }
            if let Some(n) = f.from_ms {
                and("t.started_ms >= ?", n.into());
            }
            if let Some(n) = f.to_ms {
                and("t.started_ms < ?", n.into());
            }
            if let Some(q) = f.query.filter(|q| !q.is_empty()) {
                let body = in_json(&q);
                let index = pieces(&body);
                args.push(like_pattern(&q).into());
                args.push(body.into());
                let mut clause = if index.is_some() {
                    MATCH_FOUND
                } else {
                    MATCH_ANY
                }
                .replace("?L", &format!("?{}", args.len() - 1))
                .replace("?B", &format!("?{}", args.len()));
                if let Some(m) = index {
                    args.push(m.into());
                    clause = clause.replace("?M", &format!("?{}", args.len()));
                }
                sql.push_str(&format!(" AND {clause}"));
            }
            if let Some((rank, id)) = f.after {
                args.push(rank.into());
                args.push(id.into());
                let (r, i) = (args.len() - 1, args.len());
                sql.push_str(&format!(
                    " AND (t.rank > ?{r} OR (t.rank = ?{r} AND t.id < ?{i}))"
                ));
            }
            args.push(i64::from(limit).into());
            sql.push_str(&format!(
                " ORDER BY t.rank, t.id DESC LIMIT ?{}",
                args.len()
            ));
            let mut stmt = conn.prepare_cached(&sql)?;
            let rows = stmt.query_map(params_from_iter(args), from_row)?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }

    /// How many tasks wait for you and how many are running.
    pub async fn task_counts(&self) -> Result<(i64, i64)> {
        self.read(|conn| {
            let n = |rank: i64| -> rusqlite::Result<i64> {
                conn.query_row("SELECT COUNT(*) FROM tasks WHERE rank = ?1", [rank], |r| {
                    r.get(0)
                })
            };
            Ok((n(0)?, n(1)?))
        })
        .await
    }

    /// The Bots with a task waiting for you (an approval or a question card
    /// open): the yellow dot on the rail (FR-bot-1).
    pub async fn bots_waiting(&self) -> Result<Vec<i64>> {
        self.read(|conn| {
            let mut stmt =
                conn.prepare_cached("SELECT DISTINCT bot_id FROM tasks WHERE rank = 0")?;
            let rows = stmt.query_map([], |r| r.get::<_, i64>(0))?;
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
                .query_row(&format!("{SELECT} WHERE t.id = ?1"), [id], from_row)
                .optional()?)
        })
        .await
    }
}

#[cfg(test)]
#[path = "list_tests.rs"]
mod tests;
