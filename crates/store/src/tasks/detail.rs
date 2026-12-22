//! What a task did: the tool calls of its events, with what each touched.

use std::collections::HashMap;

use rusqlite::{OptionalExtension, params};
use serde_json::Value;

use super::list::{TaskRow, from_row, select};
use crate::Db;
use crate::error::Result;

/// Most steps listed for one task.
const MAX_STEPS: usize = anybot_core::limits::TASK_DETAIL_MAX_STEPS;
/// Longest result excerpt kept per step, in characters.
const EXCERPT: usize = 240;

/// One tool call of a task.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    /// Seq of the call event.
    pub seq: i64,
    /// The tool.
    pub name: String,
    /// `read`, `write`, `run`, `send`, or none.
    pub kind: Option<String>,
    /// What it touched: a path, a command, an address.
    pub target: String,
    /// `done`, `failed`, `denied`, `stopped`, or `running` while it has not ended.
    pub outcome: String,
    /// How long it took.
    pub duration_ms: Option<i64>,
    /// The start of what it returned.
    pub excerpt: String,
}

/// A task and its steps.
#[derive(Debug, Clone, PartialEq)]
pub struct TaskDetail {
    /// The task.
    pub task: TaskRow,
    /// Its tool calls, oldest first.
    pub steps: Vec<Step>,
    /// Whether the list was cut at the most steps shown.
    pub truncated: bool,
}

/// What a call touched, from its arguments.
fn target_of(args: &Value) -> String {
    ["path", "command", "url", "query", "pattern", "app", "id"]
        .iter()
        .find_map(|k| args.get(*k).and_then(Value::as_str))
        .unwrap_or_default()
        .chars()
        .take(300)
        .collect()
}

impl Db {
    /// A task with every tool call it made.
    pub async fn task_detail(&self, id: i64) -> Result<Option<TaskDetail>> {
        self.read(move |conn| {
            let task = conn
                .query_row(&format!("{} WHERE t.id = ?1", select()), [id], from_row)
                .optional()?;
            let Some(task) = task else {
                return Ok(None);
            };
            let until: i64 = conn.query_row(
                "SELECT COALESCE(MIN(id), 9223372036854775807) FROM tasks
                 WHERE thread_id = ?1 AND id > ?2",
                params![task.thread_id, id],
                |r| r.get(0),
            )?;
            let mut stmt = conn.prepare_cached(
                "SELECT seq, kind, body FROM events
                 WHERE thread_id = ?1 AND seq >= ?2 AND seq < ?3
                   AND kind IN ('tool.call', 'tool.finished') ORDER BY seq",
            )?;
            let mut rows = stmt.query(params![task.thread_id, id, until])?;
            let mut steps: Vec<Step> = Vec::new();
            let mut at: HashMap<String, usize> = HashMap::new();
            let mut truncated = false;
            while let Some(r) = rows.next()? {
                let (seq, kind, body) = (
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    crate::pack::column(r, 2)?,
                );
                let b: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
                let call = b.get("id").and_then(Value::as_str).unwrap_or_default();
                if kind == "tool.call" {
                    if steps.len() >= MAX_STEPS {
                        truncated = true;
                        break;
                    }
                    at.insert(call.to_owned(), steps.len());
                    steps.push(Step {
                        seq,
                        name: b
                            .get("name")
                            .and_then(Value::as_str)
                            .unwrap_or("?")
                            .to_owned(),
                        kind: b.get("kind").and_then(Value::as_str).map(str::to_owned),
                        target: b.get("args").map(target_of).unwrap_or_default(),
                        outcome: "running".into(),
                        duration_ms: None,
                        excerpt: String::new(),
                    });
                } else if let Some(s) = at.get(call).and_then(|i| steps.get_mut(*i)) {
                    s.outcome = b
                        .get("outcome")
                        .and_then(Value::as_str)
                        .unwrap_or("done")
                        .to_owned();
                    s.duration_ms = b.get("duration_ms").and_then(Value::as_i64);
                    s.excerpt = b
                        .get("text")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .chars()
                        .take(EXCERPT)
                        .collect();
                }
            }
            Ok(Some(TaskDetail {
                task,
                steps,
                truncated,
            }))
        })
        .await
    }
}

#[cfg(test)]
#[path = "detail_tests.rs"]
mod tests;
