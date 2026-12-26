//! Tasks, usage and tool counts, worked out from the events as they are
//! appended (and rebuilt from them with [`Db::rebuild_derived`]).
//!
//! A task is one message of the person (an interjection is not one) and what
//! it set going. Its status comes from the events, never from what a Bot says:
//! `running`, `waiting` (for the person), `done`, `failed`, `stopped` or
//! `interrupted`.

mod cost;
#[cfg(test)]
mod cost_tests;
mod detail;
mod find;
mod list;
#[cfg(test)]
mod perf_tests;
#[cfg(test)]
mod tests;
mod usage;

pub use detail::{Step, TaskDetail};
pub use list::{TaskFilter, TaskRow};
pub use usage::{DayUse, ToolUse, UsageReport};

use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde_json::Value;

use crate::NewEvent;
use crate::error::Result;
use crate::files::register_attachments;

/// No new event for this long marks a running task as maybe stuck.
pub const STUCK_MS: i64 = 15 * 60 * 1000;
const HOUR_MS: i64 = 3_600_000;
/// Longest task text kept, in characters.
const TEXT_CHARS: usize = 300;

/// Sorting rank: the ones waiting for the person first, then running.
fn rank(status: &str) -> i64 {
    match status {
        "waiting" => 0,
        "running" => 1,
        _ => 2,
    }
}

fn num(b: &Value, key: &str) -> i64 {
    b.get(key)
        .and_then(Value::as_i64)
        .unwrap_or(0)
        .clamp(0, i64::MAX)
}

fn set_status(tx: &Transaction<'_>, task: i64, status: &str) -> Result<()> {
    tx.execute(
        "UPDATE tasks SET status = ?1, rank = ?2 WHERE id = ?3",
        params![status, rank(status), task],
    )?;
    Ok(())
}

/// The status a turn's end gives its task.
fn end_status(b: &Value) -> &'static str {
    let reason = b.get("reason").and_then(Value::as_str);
    let kind = b.get("error_kind").and_then(Value::as_str);
    match (reason, kind) {
        (_, Some("interrupted")) | (Some("interrupted"), _) => "interrupted",
        (Some("failed"), _) => "failed",
        (Some("stopped"), _) => "stopped",
        _ => "done",
    }
}

fn start_task(tx: &Transaction<'_>, seq: u64, at_ms: i64, e: &NewEvent, b: &Value) -> Result<()> {
    let Some(thread) = e.thread_id else {
        return Ok(());
    };
    register_attachments(tx, at_ms, e, b)?;
    if b.get("from_queue").is_some() {
        return touch(tx, thread, at_ms);
    }
    let text: String = b
        .get("text")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .chars()
        .take(TEXT_CHARS)
        .collect();
    tx.execute(
        "INSERT OR IGNORE INTO tasks (id, bot_id, thread_id, text, started_ms, last_ms, status, rank)
         VALUES (?1, ?2, ?3, ?4, ?5, ?5, 'running', 1)",
        params![seq, e.bot_id.unwrap_or(0), thread, text, at_ms],
    )?;
    Ok(())
}

fn touch(tx: &Transaction<'_>, thread: i64, at_ms: i64) -> Result<()> {
    tx.execute(
        "UPDATE tasks SET last_ms = ?1 WHERE id = (SELECT MAX(id) FROM tasks WHERE thread_id = ?2)",
        params![at_ms, thread],
    )?;
    Ok(())
}

fn hour_bump(tx: &Transaction<'_>, at_ms: i64, bot: i64, tool: &str) -> Result<()> {
    tx.execute(
        "INSERT INTO tool_hourly (hour, bot_id, tool, n) VALUES (?1, ?2, ?3, 1)
         ON CONFLICT (hour, bot_id, tool) DO UPDATE SET n = n + 1",
        params![at_ms / HOUR_MS, bot, tool],
    )?;
    Ok(())
}

/// A click of the screen tool at a point of the picture, not on an element it named:
/// the usage page counts these, so a Bot that clicks too much by position can be taught another way (FR-act-16).
fn coordinate_click(tool: &str, args: Option<&Value>) -> bool {
    let Some(a) = args else { return false };
    let is = |k: &str| a.get(k).is_some_and(|v| !v.is_null());
    matches!(tool, "computer" | "screen")
        && a.get("action").and_then(Value::as_str) == Some("click")
        && is("x")
        && is("y")
        && !is("id")
        && !is("name")
}

fn tool_call(tx: &Transaction<'_>, task: i64, at_ms: i64, bot: i64, b: &Value) -> Result<()> {
    let column = match b.get("kind").and_then(Value::as_str) {
        Some("read") => Some("reads"),
        Some("write") => Some("writes"),
        Some("run") => Some("runs"),
        Some("send") => Some("sends"),
        _ => None,
    };
    let bump = column.map_or(String::new(), |c| format!(", {c} = {c} + 1"));
    tx.execute(
        &format!("UPDATE tasks SET steps = steps + 1, last_ms = ?2{bump} WHERE id = ?1"),
        params![task, at_ms],
    )?;
    let name = b.get("name").and_then(Value::as_str).unwrap_or("?");
    hour_bump(tx, at_ms, bot, name)?;
    if coordinate_click(name, b.get("args")) {
        hour_bump(tx, at_ms, bot, "click")?;
    }
    Ok(())
}

fn model_call(tx: &Transaction<'_>, task: i64, at_ms: i64, bot: i64, b: &Value) -> Result<()> {
    let (input, output) = (num(b, "input"), num(b, "output"));
    let (cache_read, cache_write) = (num(b, "cache_read"), num(b, "cache_write"));
    tx.execute(
        "UPDATE tasks SET input = input + ?2, output = output + ?3, last_ms = ?4,
           cache_read = cache_read + ?5, cache_write = cache_write + ?6 WHERE id = ?1",
        params![task, input, output, at_ms, cache_read, cache_write],
    )?;
    model_use(tx, at_ms, bot, b)
}

/// Count one call to a model for its Bot (0: none) and service.
fn model_use(tx: &Transaction<'_>, at_ms: i64, bot: i64, b: &Value) -> Result<()> {
    let model = b.get("model").and_then(Value::as_str).unwrap_or_default();
    tx.execute(
        "INSERT INTO usage_hourly
           (hour, bot_id, provider_id, model, calls, input, output, cache_read, cache_write)
         VALUES (?1, ?2, ?3, ?4, 1, ?5, ?6, ?7, ?8)
         ON CONFLICT (hour, bot_id, provider_id, model) DO UPDATE SET
           calls = calls + 1, input = input + ?5, output = output + ?6,
           cache_read = cache_read + ?7, cache_write = cache_write + ?8",
        params![
            at_ms / HOUR_MS,
            bot,
            num(b, "provider_id"),
            model,
            num(b, "input"),
            num(b, "output"),
            num(b, "cache_read"),
            num(b, "cache_write")
        ],
    )?;
    Ok(())
}

fn turn_ended(tx: &Transaction<'_>, task: i64, at_ms: i64, b: &Value) -> Result<()> {
    let provider = b.get("provider_id").and_then(Value::as_i64);
    let model = b.get("model").and_then(Value::as_str);
    let open: i64 = tx.query_row(
        "UPDATE tasks SET open_turns = MAX(open_turns - 1, 0), last_ms = ?2,
           provider_id = COALESCE(?3, provider_id), model = COALESCE(?4, model)
         WHERE id = ?1 RETURNING open_turns",
        params![task, at_ms, provider, model],
        |r| r.get(0),
    )?;
    if open == 0 {
        let status = end_status(b);
        tx.execute(
            "UPDATE tasks SET status = ?2, rank = ?3, ended_ms = ?4 WHERE id = ?1",
            params![task, status, rank(status), at_ms],
        )?;
    }
    Ok(())
}

/// The person took back the message the task is of, before any turn read it: no turn will end it.
fn taken_back(tx: &Transaction<'_>, task: i64, at_ms: i64, b: &Value) -> Result<()> {
    if b.get("queue_seq").and_then(Value::as_i64) == Some(task) {
        tx.execute(
            "UPDATE tasks SET status = 'stopped', rank = ?2, last_ms = ?3, ended_ms = ?3
             WHERE id = ?1 AND open_turns = 0",
            params![task, rank("stopped"), at_ms],
        )?;
    }
    Ok(())
}

/// Keep the derived tables up to date with one appended event, inside the
/// transaction that stores it.
pub(crate) fn apply(tx: &Transaction<'_>, seq: u64, at_ms: i64, e: &NewEvent) -> Result<()> {
    let kind = e.kind.as_str();
    let Some(thread) = e.thread_id else {
        // made outside any conversation (tidying memory, a workflow's card): no task, but it was paid for
        if kind == "model.call" {
            let b: Value = serde_json::from_str(&e.body).unwrap_or(Value::Null);
            return model_use(tx, at_ms, e.bot_id.unwrap_or(0), &b);
        }
        return Ok(());
    };
    if !matches!(
        kind,
        "chat.user"
            | "turn.started"
            | "tool.call"
            | "tool.finished"
            | "model.call"
            | "gate.asked"
            | "gate.answered"
            | "loop.paused"
            | "loop.resolved"
            | "turn.ended"
            | "interject.cancelled"
    ) {
        return Ok(());
    }
    let b: Value = serde_json::from_str(&e.body).unwrap_or(Value::Null);
    if kind == "chat.user" {
        return start_task(tx, seq, at_ms, e, &b);
    }
    let task: Option<(i64, i64)> = tx
        .query_row(
            "SELECT id, bot_id FROM tasks WHERE thread_id = ?1 ORDER BY id DESC LIMIT 1",
            [thread],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let Some((task, owner)) = task else {
        return Ok(());
    };
    let bot = e.bot_id.unwrap_or(owner);
    match kind {
        "turn.started" => {
            tx.execute(
                "UPDATE tasks SET open_turns = open_turns + 1, last_ms = ?2, ended_ms = NULL WHERE id = ?1",
                params![task, at_ms],
            )?;
            set_status(tx, task, "running")?;
        }
        "tool.call" => tool_call(tx, task, at_ms, bot, &b)?,
        "tool.finished" => {
            let failed = b.get("outcome").and_then(Value::as_str) == Some("failed");
            tx.execute(
                "UPDATE tasks SET failed = failed + ?2, last_ms = ?3 WHERE id = ?1",
                params![task, i64::from(failed), at_ms],
            )?;
        }
        "model.call" => model_call(tx, task, at_ms, bot, &b)?,
        "interject.cancelled" => taken_back(tx, task, at_ms, &b)?,
        "gate.asked" | "loop.paused" => set_status(tx, task, "waiting")?,
        "gate.answered" | "loop.resolved" => set_status(tx, task, "running")?,
        _ => turn_ended(tx, task, at_ms, &b)?,
    }
    Ok(())
}

/// Work the derived tables out again from the events.
pub(crate) fn rebuild(conn: &mut Connection) -> Result<()> {
    let tx = conn.transaction()?;
    for t in [
        "tasks",
        "usage_hourly",
        "tool_hourly",
        "files WHERE dir = 'in'",
    ] {
        tx.execute(&format!("DELETE FROM {t}"), [])?;
    }
    {
        let mut stmt = tx.prepare(&format!(
            "SELECT {} FROM events WHERE thread_id IS NOT NULL OR kind = 'model.call' ORDER BY seq",
            crate::events::COLUMNS
        ))?;
        let mut rows = stmt.query([])?;
        while let Some(r) = rows.next()? {
            let ev = crate::events::from_row(r)?;
            apply(&tx, ev.seq, ev.at_ms, &ev.data)?;
        }
    }
    crate::flows::rebuild(&tx)?;
    tx.commit()?;
    Ok(())
}

/// Fill the tables from the events when they are empty and events exist
/// (a database that was migrated from before they existed).
pub(crate) fn backfill(conn: &mut Connection) -> Result<()> {
    let table: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'tasks')",
        [],
        |r| r.get(0),
    )?;
    if !table {
        return Ok(());
    }
    let has_tasks: bool = conn.query_row("SELECT EXISTS(SELECT 1 FROM tasks)", [], |r| r.get(0))?;
    let has_msgs: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM events WHERE kind = 'chat.user')",
        [],
        |r| r.get(0),
    )?;
    if has_tasks || !has_msgs {
        return Ok(());
    }
    rebuild(conn)
}

impl crate::Db {
    /// Throw the tasks, usage and counts away and work them out again from
    /// the events (what shows on screen must be the same either way).
    pub async fn rebuild_derived(&self) -> Result<()> {
        self.write(rebuild).await
    }
}
