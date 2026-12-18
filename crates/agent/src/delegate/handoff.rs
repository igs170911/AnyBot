//! Structured delegation handoff (`ask_bot`): inspect the asked Bot's turn
//! events so incomplete assessments, partial progress, failures and waiting
//! cards are faithfully surfaced to the asking Bot and main thread (INV-ask-2).

use anybot_store::{Db, Event};
use anybot_tools::{ToolContext, ToolOutput};
use serde_json::{Value, json};
use tokio::sync::watch;

use crate::projection::{Item, Status};

/// Maximum failed/denied tool call summaries attached to an incomplete handoff.
const MAX_FAILED_TOOLS: usize = 3;

/// Facts extracted from one delegated turn's durable events.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(super) struct TurnFacts {
    pub reason: Option<String>,
    pub assessment: Option<String>,
    pub open_effects: usize,
    pub steps: u64,
    pub timed_out: bool,
    pub failed_tools: Vec<String>,
}

/// Whether the asked Bot's final assessment indicates work was not fully completed.
pub(super) fn is_incomplete_assessment(assessment: Option<&str>, open_effects: usize) -> bool {
    open_effects > 0
        || matches!(
            assessment,
            Some("unverified" | "partial" | "blocked" | "failed" | "pending")
        )
}

fn first_line(s: &str) -> String {
    s.lines().next().unwrap_or("").chars().take(80).collect()
}

/// Extract deterministic completion and failure evidence from one delegated turn.
pub(super) fn extract_facts(events: &[Event]) -> TurnFacts {
    let mut facts = TurnFacts::default();
    for ev in events {
        let Ok(body) = serde_json::from_str::<Value>(&ev.data.body) else {
            continue;
        };
        match ev.data.kind.as_str() {
            "turn.ended" => {
                facts.reason = body
                    .get("reason")
                    .and_then(Value::as_str)
                    .map(str::to_owned);
                facts.assessment = body
                    .get("assessment")
                    .and_then(Value::as_str)
                    .map(str::to_owned);
                facts.open_effects = body
                    .get("open_effects")
                    .and_then(Value::as_u64)
                    .and_then(|n| usize::try_from(n).ok())
                    .unwrap_or(0);
                facts.steps = body.get("steps").and_then(Value::as_u64).unwrap_or(0);
            }
            "turn.note" => {
                if body
                    .get("text")
                    .and_then(Value::as_str)
                    .is_some_and(|t| t.contains("note_nobody_answered"))
                {
                    facts.timed_out = true;
                }
            }
            "tool.finished" => {
                if let Some(summary) = failed_tool_summary(&body) {
                    facts.failed_tools.push(summary);
                }
            }
            _ => {}
        }
    }
    if facts.failed_tools.len() > MAX_FAILED_TOOLS {
        let keep_from = facts.failed_tools.len() - MAX_FAILED_TOOLS;
        facts.failed_tools.drain(..keep_from);
    }
    facts
}

fn failed_tool_summary(body: &Value) -> Option<String> {
    let outcome = body.get("outcome").and_then(Value::as_str)?;
    if outcome == "done" {
        return None;
    }
    let tool = body.get("name").and_then(Value::as_str).unwrap_or("tool");
    let kind = body.get("error_kind").and_then(Value::as_str);
    let text = first_line(body.get("text").and_then(Value::as_str).unwrap_or(""));
    let tag = match kind {
        Some(k) if !k.is_empty() => format!("{outcome}/{k}"),
        _ => outcome.to_owned(),
    };
    if text.is_empty() {
        Some(format!("{tool} ({tag})"))
    } else {
        Some(format!("{tool} ({tag}): {text}"))
    }
}

fn attach_facts(link: &mut Value, status: &str, facts: &TurnFacts) {
    link["delegation_status"] = json!(status);
    link["steps"] = json!(facts.steps);
    link["open_effects"] = json!(facts.open_effects);
    if let Some(ref a) = facts.assessment {
        link["assessment"] = json!(a);
    }
    if !facts.failed_tools.is_empty() {
        link["failed_tools"] = json!(facts.failed_tools);
    }
}

fn fail_with(
    link: &mut Value,
    status: &str,
    facts: &TurnFacts,
    head: String,
    partial: &str,
) -> ToolOutput {
    attach_facts(link, status, facts);
    ToolOutput::error(crate::words::ask_with_context(
        head,
        facts.steps,
        &facts.failed_tools,
        partial,
    ))
}

/// Build the `ask_bot` tool output from the delegated turn's events and projection.
pub(super) fn summarize(
    name: &str,
    events: &[Event],
    items: &[Item],
    link: &mut Value,
) -> ToolOutput {
    let facts = extract_facts(events);
    let last = items.iter().rev().find_map(|i| match i {
        Item::Bot {
            text,
            status,
            error,
            ..
        } => Some((text.trim(), *status, error.as_ref())),
        _ => None,
    });
    match last {
        Some((text, Status::Done, _))
            if !text.is_empty()
                && !is_incomplete_assessment(facts.assessment.as_deref(), facts.open_effects) =>
        {
            attach_facts(link, "completed", &facts);
            ToolOutput::ok(text)
        }
        Some((text, Status::Done, _))
            if is_incomplete_assessment(facts.assessment.as_deref(), facts.open_effects) =>
        {
            let assess = facts.assessment.as_deref().unwrap_or("unverified");
            attach_facts(link, "incomplete", &facts);
            ToolOutput::error(crate::words::ask_incomplete(
                name,
                assess,
                facts.open_effects,
                facts.steps,
                &facts.failed_tools,
                text,
            ))
        }
        Some((_, Status::Done, _)) => {
            fail_with(link, "empty", &facts, crate::words::ask_no_text(name), "")
        }
        Some((text, Status::Stopped, _)) => {
            let (status, head) = if facts.timed_out {
                ("timed_out", crate::words::ask_timed_out(name))
            } else {
                ("stopped", crate::words::ask_stopped(name))
            };
            fail_with(link, status, &facts, head, text)
        }
        Some((text, status, Some(err))) => {
            let label = if status == Status::Interrupted {
                "interrupted"
            } else {
                "failed"
            };
            let head = crate::words::ask_failed(name, &err.message);
            fail_with(link, label, &facts, head, text)
        }
        Some((text, _, None)) => fail_with(
            link,
            "failed",
            &facts,
            crate::words::ask_failed(name, "?"),
            text,
        ),
        None => {
            attach_facts(link, "failed", &facts);
            ToolOutput::error(crate::words::ask_failed(name, "?"))
        }
    }
}

/// Wait for the delegated thread to finish while forwarding blocking cards
/// (`gate.asked`, `loop.paused`) and their resolution to the asking thread's
/// `tool.progress` stream so the user and parent turn never lose visibility.
pub(super) async fn wait_and_relay(
    db: &Db,
    thread_id: i64,
    bot_name: &str,
    mut last_seq: u64,
    mut ended: watch::Receiver<bool>,
    link: &Value,
    ctx: &ToolContext,
) {
    let mut rx = db.subscribe();
    let mut waiting = false;
    loop {
        if *ended.borrow() {
            return;
        }
        let closed = tokio::select! {
            biased;
            _ = ended.wait_for(|over| *over) => return,
            recv = rx.recv() => matches!(recv, Err(tokio::sync::broadcast::error::RecvError::Closed)),
        };
        if closed {
            let _ = ended.wait_for(|over| *over).await;
            return;
        }
        relay_new_events(
            db,
            thread_id,
            bot_name,
            &mut last_seq,
            &mut waiting,
            link,
            ctx,
        )
        .await;
    }
}

async fn relay_new_events(
    db: &Db,
    thread_id: i64,
    bot_name: &str,
    last_seq: &mut u64,
    waiting: &mut bool,
    link: &Value,
    ctx: &ToolContext,
) {
    let Ok(events) = db
        .thread_range(thread_id, last_seq.saturating_add(1), 64)
        .await
    else {
        return;
    };
    for ev in events {
        *last_seq = (*last_seq).max(ev.seq);
        let Ok(body) = serde_json::from_str::<Value>(&ev.data.body) else {
            continue;
        };
        let update = match ev.data.kind.as_str() {
            "gate.asked" => {
                *waiting = true;
                let tool = body.get("tool").and_then(Value::as_str).unwrap_or("tool");
                let mut detail = link.clone();
                detail["waiting"] = json!("approval");
                Some((crate::words::ask_waiting_approval(bot_name, tool), detail))
            }
            "loop.paused" => {
                *waiting = true;
                let kind = body.get("kind").and_then(Value::as_str).unwrap_or("stuck");
                let mut detail = link.clone();
                detail["waiting"] = json!(kind);
                Some((crate::words::ask_waiting_pause(bot_name, kind), detail))
            }
            "gate.decided" | "loop.resolved" if *waiting => {
                *waiting = false;
                Some((crate::words::ask_resumed(bot_name), link.clone()))
            }
            _ => None,
        };
        if let Some((text, detail)) = update {
            let live = json!({ "id": ctx.call_id, "text": text, "detail": detail });
            let _ = ctx.emit("tool.progress", &live).await;
        }
    }
}
