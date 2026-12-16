//! A step's prompt is written as what was added to an earlier prompt of the same conversation
//! (`after`: which step, how many messages of it are kept), so the log stays small. This puts a
//! prompt back together from the rows of a conversation, and rewrites a row as a whole prompt
//! when the row it builds on is about to go (the upkeep removes prompts after a week).

use std::collections::HashSet;

use rusqlite::{Connection, params};
use serde_json::Value;

use crate::error::Result;

/// A `step.prompt` event, as the chain reads it.
#[derive(Debug, Clone)]
pub struct PromptRow {
    /// The event's number in the log (rows are given oldest first).
    pub seq: i64,
    /// The turn that sent it.
    pub turn: Option<i64>,
    /// The step of that turn.
    pub step: Option<i64>,
    /// The event body (JSON).
    pub body: String,
}

/// Which earlier row a row is added to: its index in `rows`, and how many messages are kept.
/// `Ok(None)` for a row that stands on its own; `Err(())` when the row it needs is not there.
fn base(
    rows: &[PromptRow],
    at: usize,
    body: &Value,
) -> std::result::Result<Option<(usize, usize)>, ()> {
    let Some(after) = body.get("after") else {
        return Ok(None);
    };
    let len = after.get("len").and_then(Value::as_u64).ok_or(())?;
    // rows written without a step (the first version) build on the turn's row before
    let step = after.get("step").and_then(Value::as_i64);
    let turn = after.get("turn").and_then(Value::as_i64).or(rows[at].turn);
    let from = rows[..at]
        .iter()
        .rposition(|r| r.turn == turn && step.is_none_or(|s| r.step == Some(s)))
        .ok_or(())?;
    Ok(Some((from, usize::try_from(len).map_err(|_| ())?)))
}

/// The whole prompt of `rows[at]` (messages as stored: big ones are still blob references);
/// `None` when a row it is built on is gone.
#[must_use]
pub fn rebuild(rows: &[PromptRow], at: usize) -> Option<Vec<Value>> {
    let mut bodies = Vec::new();
    let mut i = at;
    loop {
        let body: Value = serde_json::from_str(&rows.get(i)?.body).unwrap_or(Value::Null);
        let next = base(rows, i, &body).ok()?;
        bodies.push((body, next.map(|(_, len)| len)));
        match next {
            Some((from, _)) => i = from,
            None => break,
        }
    }
    let mut messages: Vec<Value> = Vec::new();
    for (body, keep) in bodies.into_iter().rev() {
        if let Some(len) = keep {
            messages.truncate(len);
        } else {
            messages.clear();
        }
        if let Some(list) = body.get("messages").and_then(Value::as_array) {
            messages.extend(list.iter().cloned());
        }
    }
    Some(messages)
}

/// Before the prompts `doomed` are deleted: every other prompt that is built on one of them is
/// written as a whole prompt, so it can still be read.
pub(crate) fn rebase_before_delete(c: &Connection, doomed: &[i64]) -> Result<()> {
    let gone: HashSet<i64> = doomed.iter().copied().collect();
    let mut threads: Vec<i64> = Vec::new();
    for seq in doomed {
        let t: Option<i64> = c
            .query_row("SELECT thread_id FROM events WHERE seq = ?1", [seq], |r| {
                r.get(0)
            })
            .ok()
            .flatten();
        if let Some(t) = t.filter(|t| !threads.contains(t)) {
            threads.push(t);
        }
    }
    for thread in threads {
        rebase_thread(c, thread, &gone)?;
    }
    Ok(())
}

fn rebase_thread(c: &Connection, thread: i64, gone: &HashSet<i64>) -> Result<()> {
    let rows: Vec<PromptRow> = {
        let mut st = c.prepare_cached(
            "SELECT seq, turn_id, step, body FROM events
             WHERE thread_id = ?1 AND kind = 'step.prompt' ORDER BY seq",
        )?;
        let found = st.query_map([thread], |r| {
            Ok(PromptRow {
                seq: r.get(0)?,
                turn: r.get(1)?,
                step: r.get(2)?,
                body: crate::pack::column(r, 3)?,
            })
        })?;
        found.collect::<rusqlite::Result<_>>()?
    };
    for (i, row) in rows.iter().enumerate() {
        if gone.contains(&row.seq) {
            continue;
        }
        let body: Value = serde_json::from_str(&row.body).unwrap_or(Value::Null);
        let Ok(Some((from, _))) = base(&rows, i, &body) else {
            continue;
        };
        if !gone.contains(&rows[from].seq) {
            continue;
        }
        let (Some(whole), Value::Object(mut o)) = (rebuild(&rows, i), body) else {
            continue;
        };
        o.remove("after");
        o.insert("messages".to_owned(), Value::Array(whole));
        let text = Value::Object(o).to_string();
        c.execute(
            "UPDATE events SET body = ?1 WHERE seq = ?2",
            params![crate::pack::stored("step.prompt", &text), row.seq],
        )?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "prompt_chain_tests.rs"]
mod tests;
