//! When no model of the Bot can write the summary: the older part of the
//! conversation is put away without one, so that it does not grow for ever.

use anybot_store::Event;
use serde_json::{Value, json};

use super::Turn;
use crate::error::Result;
use crate::looping::{RECENT_SAYINGS, boundary_when, recent_user};

/// Summaries that could not be written, one after the other, before the older part goes without one.
const FAILURES: usize = 3;
/// The note of one that could not be written.
const FAILED: &str = "note_summary_failed";
/// Longest piece of the summary before that stays, in characters.
const EARLIER_CHARS: usize = 6_000;
/// Longest piece of each of the user's older sayings that stays, in characters.
const SAYING_CHARS: usize = 300;

impl Turn<'_> {
    /// Whether the summary that failed just now is the last of [`FAILURES`] while the model did answer in between:
    /// a service that is away for a while is no reason to put anything away.
    pub(super) async fn failed_often(&self) -> Result<bool> {
        let events = self.agent.prompt_recent(self.thread).await?;
        Ok(failures(&events) + 1 >= FAILURES)
    }

    /// Put away everything before the last messages without a summary of it: what stays is the summary before,
    /// `short` (one that was too short to stand for it), and the user's own latest words. All of it can still be
    /// read in the log. `false` if there is nothing to put away.
    pub(super) async fn put_away_older(&mut self, short: Option<&str>) -> Result<bool> {
        let events = self.agent.prompt_recent(self.thread).await?;
        let Some(boundary) = boundary_when(&events, self.set.keep, true) else {
            return Ok(false);
        };
        let said = recent_user(&events, boundary, RECENT_SAYINGS, &self.zone);
        let body = json!({
            "text": text_of(earlier(&events).as_deref(), short),
            "keep_from_seq": boundary,
            "recent_user": said.iter().map(|s| clip(s, SAYING_CHARS)).collect::<Vec<_>>(),
            "state": self.turn_live_state().await?,
        });
        self.summarized_at = Some(self.step);
        self.emit("context.summary", body).await?;
        self.reload().await?;
        self.say("note_put_away").await
    }
}

fn body(e: &Event) -> Value {
    serde_json::from_str(&e.data.body).unwrap_or(Value::Null)
}

/// How many summaries failed since the last one, each with an answer of the model after it.
fn failures(events: &[Event]) -> usize {
    let from = events
        .iter()
        .rposition(|e| e.data.kind == "context.summary")
        .map_or(0, |i| i + 1);
    let (mut count, mut open) = (0, false);
    for e in &events[from..] {
        match e.data.kind.as_str() {
            "turn.note" => open |= body(e)["text"].as_str().is_some_and(|t| t.contains(FAILED)),
            "model.call" if open => {
                let b = body(e);
                if b["error_kind"].is_null() && b["purpose"].is_null() {
                    (count, open) = (count + 1, false);
                }
            }
            _ => {}
        }
    }
    count
}

/// The summary in place now, without the line that said something had been put away.
fn earlier(events: &[Event]) -> Option<String> {
    let last = events.iter().rfind(|e| e.data.kind == "context.summary")?;
    let text = body(last)["text"].as_str()?.to_owned();
    let text = text
        .strip_prefix(crate::summary_words::PUT_AWAY)
        .unwrap_or(&text);
    Some(text.trim().to_owned()).filter(|t| !t.is_empty())
}

fn text_of(earlier: Option<&str>, short: Option<&str>) -> String {
    let mut parts = vec![crate::summary_words::PUT_AWAY.to_owned()];
    parts.extend(earlier.map(|t| clip(t, EARLIER_CHARS)));
    parts.extend(short.map(|t| t.trim().to_owned()));
    parts.join("\n\n")
}

fn clip(text: &str, chars: usize) -> String {
    match text.char_indices().nth(chars) {
        Some((at, _)) => format!("{}…", &text[..at]),
        None => text.to_owned(),
    }
}

#[cfg(test)]
mod tests;
