//! The memory that goes with a user message (FR-mem-18, 19): found once, when the turn for the message starts, and kept in an event so it never changes.

use anybot_store::{NewEvent, Thread};
use serde_json::{Value, json};

use crate::agent::Agent;
use crate::error::Result;

/// Whether the latest user message in `thread` came from live voice chat.
pub(super) async fn latest_is_voice(agent: &Agent, thread: &Thread) -> Result<bool> {
    let said = agent
        .db()
        .thread_events_of_kind(thread.id, "chat.user", 0, u64::MAX)
        .await?;
    Ok(said.last().is_some_and(|e| {
        serde_json::from_str::<Value>(&e.data.body)
            .ok()
            .and_then(|v| v.get("voice")?.as_bool())
            == Some(true)
    }))
}

/// The skill list (③) and the always-there memory (④) of the prompt; a group member has neither yet.
/// A voice chat turn keeps memory while omitting skills for low-latency spoken replies.
/// Memory is looked up for the message that starts the turn first.
pub(super) async fn sections(
    agent: &Agent,
    thread: &Thread,
    who: i64,
    group: bool,
    voice_chat: bool,
) -> Result<(String, String)> {
    if group {
        return Ok((String::new(), String::new()));
    }
    carry(agent, thread, who).await?;
    let context = agent.context();
    let skills = if voice_chat {
        String::new()
    } else {
        context.skills_index(who).await
    };
    Ok((skills, context.memory_pinned(who).await))
}

/// Look in memory for the latest message of the thread, unless that was done
/// before (a retry, a regenerated answer or a later turn reuses what was kept).
pub(super) async fn carry(agent: &Agent, thread: &Thread, who: i64) -> Result<()> {
    let db = agent.db();
    // only the person's messages and what was carried after the last one: not the whole thread
    let said = db
        .thread_events_of_kind(thread.id, "chat.user", 0, u64::MAX)
        .await?;
    let Some(last) = said.last() else {
        return Ok(());
    };
    let carried = db
        .thread_events_of_kind(thread.id, "memory.carried", last.seq, u64::MAX)
        .await?;
    let done = carried.iter().any(|e| {
        e.data.kind == "memory.carried"
            && serde_json::from_str::<Value>(&e.data.body)
                .ok()
                .and_then(|v| v.get("seq")?.as_u64())
                == Some(last.seq)
    });
    let body: Value = serde_json::from_str(&last.data.body).unwrap_or(Value::Null);
    let text = body.get("text").and_then(Value::as_str).unwrap_or("");
    if done || text.trim().is_empty() {
        return Ok(());
    }
    keep_for(agent, thread, who, last.seq, text).await?;
    Ok(())
}

/// Look in memory for the message at `seq` and keep what was found in an event;
/// returns the text for the model, as the prompt built from the events has it (empty when
/// nothing was found, or the model still sees all of it). Also used for
/// a message sent while the Bot worked, so it brings memory like any other.
pub(super) async fn keep_for(
    agent: &Agent,
    thread: &Thread,
    who: i64,
    seq: u64,
    text: &str,
) -> Result<String> {
    let found = agent.context().memory_for_message(who, text).await;
    let mut event = NewEvent::new(
        "memory.carried",
        "system",
        json!({ "seq": seq, "pieces": found.pieces, "items": found.items }).to_string(),
    );
    event.thread_id = Some(thread.id);
    event.bot_id = Some(who);
    agent.db().append(event).await?;
    if found.pieces.is_empty() {
        return Ok(String::new());
    }
    let events = agent.prompt_recent(thread).await?;
    Ok(crate::prompt::memory_told(&events, seq))
}
