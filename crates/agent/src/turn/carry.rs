//! The memory that goes with a user message (FR-mem-18, 19): found once, when the turn for the message starts, and kept in an event so it never changes.

use anybot_store::{NewEvent, Thread};
use serde_json::{Value, json};

use crate::agent::Agent;
use crate::error::Result;

/// The skill list (③) and the always-there memory (④) of the prompt; a group member has neither yet.
/// Memory is looked up for the message that starts the turn first.
pub(super) async fn sections(
    agent: &Agent,
    thread: &Thread,
    who: i64,
    group: bool,
) -> Result<(String, String)> {
    if group {
        return Ok((String::new(), String::new()));
    }
    carry(agent, thread, who).await?;
    let context = agent.context();
    Ok((
        context.skills_index(who).await,
        context.memory_pinned(who).await,
    ))
}

/// Look in memory for the latest message of the thread, unless that was done
/// before (a retry, a regenerated answer or a later turn reuses what was kept).
/// A message sent while the Bot worked brings none.
pub(super) async fn carry(agent: &Agent, thread: &Thread, who: i64) -> Result<()> {
    let db = agent.db();
    let history = db.thread_history(thread.id).await?;
    let Some(last) = history.iter().rev().find(|e| e.data.kind == "chat.user") else {
        return Ok(());
    };
    let done = history.iter().any(|e| {
        e.data.kind == "memory.carried"
            && serde_json::from_str::<Value>(&e.data.body)
                .ok()
                .and_then(|v| v.get("seq")?.as_u64())
                == Some(last.seq)
    });
    let body: Value = serde_json::from_str(&last.data.body).unwrap_or(Value::Null);
    let text = body.get("text").and_then(Value::as_str).unwrap_or("");
    let interjected = body.get("interjected").and_then(Value::as_bool) == Some(true);
    if done || interjected || text.trim().is_empty() {
        return Ok(());
    }
    let found = agent.context().memory_for_message(who, text).await;
    let mut event = NewEvent::new(
        "memory.carried",
        "system",
        json!({ "seq": last.seq, "text": found }).to_string(),
    );
    event.thread_id = Some(thread.id);
    event.bot_id = Some(who);
    db.append(event).await?;
    Ok(())
}
