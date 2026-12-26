//! What is going on across every conversation: the ones that wait for the person, the ones being
//! worked on, and what ended lately (the 「現在」 page).

use rusqlite::{Connection, OptionalExtension, Row, params};

use super::gist::gist;
use super::list::shown_text;
use super::state::{failed_sql, unread_sql};
use crate::Db;
use crate::error::Result;
use crate::settings::now_ms;
use crate::tasks::STUCK_MS;

/// How long something that ended stays on the page once it was looked at.
const RECENT_MS: i64 = 24 * 3_600_000;
/// Something not looked at yet stays longer than that, but not for ever.
const UNSEEN_MS: i64 = 7 * RECENT_MS;

/// One conversation, by its newest task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NowThread {
    /// The conversation.
    pub thread_id: i64,
    /// Its Bot (or group chat).
    pub bot_id: i64,
    /// Its title; empty until it has one.
    pub title: String,
    /// The start of what was asked last.
    pub text: String,
    /// `waiting`, `running`, `done`, `failed`, `stopped` or `interrupted`.
    pub status: String,
    /// When that was asked.
    pub started_ms: i64,
    /// Its newest event.
    pub last_ms: i64,
    /// When it ended, if it has.
    pub ended_ms: Option<i64>,
    /// Tool calls of it.
    pub steps: i64,
    /// Running with no event for a long time.
    pub stuck: bool,
    /// This device has not looked at how it ended.
    pub unseen: bool,
    /// What the Bot said last, in one line; empty when it said nothing.
    pub line: String,
    /// Why it failed: `(kind, message, service)`.
    pub error: Option<(Option<String>, String, Option<i64>)>,
    /// The project folder it works in.
    pub project_dir: Option<String>,
}

fn row(r: &Row<'_>) -> rusqlite::Result<NowThread> {
    let status: String = r.get(4)?;
    let last_ms: i64 = r.get(6)?;
    Ok(NowThread {
        thread_id: r.get(0)?,
        bot_id: r.get(1)?,
        title: r.get(2)?,
        text: r.get(3)?,
        started_ms: r.get(5)?,
        last_ms,
        ended_ms: r.get(7)?,
        steps: r.get(8)?,
        stuck: status == "running" && now_ms() - last_ms > STUCK_MS,
        unseen: r.get::<_, bool>(9)? || r.get::<_, bool>(10)?,
        status,
        line: String::new(),
        error: None,
        project_dir: r.get(12)?,
    })
}

/// The newest event of a kind in the thread since `from`; a call to a model only if it is a step of a turn
/// (one with a `purpose`, like a summary, may end after the turn did).
fn newest(
    conn: &Connection,
    thread: i64,
    kind: &str,
    from: i64,
) -> rusqlite::Result<Option<serde_json::Value>> {
    let body: Option<String> = conn
        .prepare_cached(
            "SELECT body FROM events WHERE thread_id = ?1 AND kind = ?2 AND seq >= ?3
               AND (kind != 'model.call' OR json_extract(body, '$.purpose') IS NULL)
             ORDER BY seq DESC LIMIT 1",
        )?
        .query_row(params![thread, kind, from], |r| r.get(0))
        .optional()?;
    Ok(body.and_then(|b| serde_json::from_str(&b).ok()))
}

/// Fill in what the Bot said and why it failed.
fn with_words(conn: &Connection, mut t: NowThread, task: i64) -> rusqlite::Result<NowThread> {
    if let Some(said) = newest(conn, t.thread_id, "text.done", task)? {
        gist(&shown_text(&said)).clone_into(&mut t.line);
    }
    if matches!(t.status.as_str(), "failed" | "interrupted") {
        let end = newest(conn, t.thread_id, "turn.ended", task)?.unwrap_or_default();
        let word = |k: &str| end.get(k).and_then(|v| v.as_str()).map(str::to_owned);
        let kind = if t.status == "interrupted" {
            Some("interrupted".to_owned())
        } else {
            word("error_kind")
        };
        // the end does not say which service it was: the call that failed does
        let mut service = None;
        for kind in ["model.call", "turn.started"] {
            if service.is_none() {
                let at = newest(conn, t.thread_id, kind, task)?;
                service = at.and_then(|b| b.get("provider_id").and_then(serde_json::Value::as_i64));
            }
        }
        t.error = Some((kind, word("message").unwrap_or_default(), service));
    }
    Ok(t)
}

impl Db {
    /// Every conversation that waits, works, or ended lately, by its newest task: waiting ones
    /// first (the longest waiting on top), then the ones at work, then what ended — not looked at
    /// yet first, newest first, at most `ended`. Deleted and archived ones never count.
    pub async fn now_threads(&self, device: &str, ended: usize) -> Result<Vec<NowThread>> {
        let device = device.to_owned();
        self.read(move |conn| {
            let mut stmt = conn.prepare_cached(&format!(
                "SELECT t.id, t.bot_id, COALESCE(NULLIF(t.title_custom, ''), t.title_auto),
                        k.text, k.status, k.started_ms, k.last_ms, k.ended_ms, k.steps, {}, {}, k.id, t.project_dir
                 FROM threads t
                 JOIN tasks k ON k.id = (SELECT MAX(id) FROM tasks WHERE thread_id = t.id)
                 WHERE t.deleted_ms IS NULL AND t.archived_ms IS NULL
                   AND (k.ended_ms IS NULL OR k.ended_ms > ?2)",
                failed_sql(),
                unread_sql(),
            ))?;
            let now = now_ms();
            let all = stmt
                .query_map(params![device, now - UNSEEN_MS], |r| {
                    Ok((row(r)?, r.get::<_, i64>(11)?))
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            let (mut open, mut over): (Vec<_>, Vec<_>) = all
                .into_iter()
                .partition(|(t, _)| matches!(t.status.as_str(), "waiting" | "running"));
            open.sort_by_key(|(t, _)| (t.status != "waiting", t.last_ms, t.thread_id));
            // one the person stopped is no news to them
            over.retain(|(t, _)| t.status != "stopped");
            over.retain(|(t, _)| t.unseen || t.ended_ms.is_some_and(|e| e > now - RECENT_MS));
            over.sort_by_key(|(t, _)| (!t.unseen, -t.ended_ms.unwrap_or(t.last_ms), -t.thread_id));
            over.truncate(ended);
            let rows = open
                .into_iter()
                .chain(over)
                .map(|(t, task)| with_words(conn, t, task))
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(rows)
        })
        .await
    }
}

#[cfg(test)]
#[path = "now_tests.rs"]
mod tests;
