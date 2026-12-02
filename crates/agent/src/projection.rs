//! The chat view as a projection of thread events.

mod steps;
#[cfg(test)]
mod tests;

pub use steps::{Card, LoopView, ResumeTool, StepItem};

use std::collections::HashMap;

use anybot_store::Event;
use serde::Serialize;
use serde_json::Value;

/// How a Bot reply stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// Still being written.
    Running,
    /// Finished.
    Done,
    /// Cut short by the user.
    Stopped,
    /// Ended by an error.
    Failed,
    /// The server stopped in the middle of it; 「繼續」 goes on from here.
    Interrupted,
}

/// Why a turn failed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TurnError {
    /// Error kind name, e.g. `quota_exceeded`.
    pub kind: Option<String>,
    /// Short message for the user.
    pub message: String,
}

/// One entry of the conversation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Item {
    /// A message from the person.
    User {
        /// Seq of the event.
        seq: u64,
        /// Time, milliseconds since the Unix epoch.
        at_ms: i64,
        /// What was said.
        text: String,
        /// The sender's id for it, if any.
        client_id: Option<String>,
        /// Files sent with it: `{id, name, bytes, image, mime}` each.
        #[serde(skip_serializing_if = "Vec::is_empty")]
        attachments: Vec<Value>,
    },
    /// A reply of the Bot.
    Bot {
        /// Turn number within the thread.
        turn_id: i64,
        /// Seq of the first event of the turn.
        seq: u64,
        /// Seq of the last event of the turn seen so far.
        end_seq: u64,
        /// Time of that event.
        at_ms: i64,
        /// The text so far, or all of it.
        text: String,
        /// How it stands.
        status: Status,
        /// Whether the text was cut short.
        interrupted: bool,
        /// Service used last.
        provider_id: Option<i64>,
        /// Model used last.
        model: Option<String>,
        /// How long the turn took.
        duration_ms: Option<u64>,
        /// Input tokens.
        input: Option<u64>,
        /// Output tokens.
        output: Option<u64>,
        /// The error, when failed.
        error: Option<Box<TurnError>>,
        /// Notes such as a model switch.
        notes: Vec<String>,
        /// The group member who answered, in a group chat.
        speaker: Option<i64>,
        /// Place in a group round: which answer this is (from 1).
        nth: Option<u32>,
        /// How many answers the round planned when this one started.
        total: Option<u32>,
        /// Earlier answers this one replaced (regenerated), oldest first.
        versions: Vec<Item>,
        /// Emoji the person put on this answer, in the order they were added.
        reactions: Vec<String>,
        /// The tools called, the card the turn waits at, the tools of an
        /// interrupted turn.
        #[serde(flatten)]
        looped: Box<LoopView>,
    },
    /// Everything before this was summarised.
    Summary {
        /// Seq of the event.
        seq: u64,
        /// Time, milliseconds since the Unix epoch.
        at_ms: i64,
        /// The summary.
        text: String,
    },
    /// A line of the chat itself, such as the hand-off limit being reached.
    Notice {
        /// Seq of the event.
        seq: u64,
        /// Time, milliseconds since the Unix epoch.
        at_ms: i64,
        /// What the line says.
        text: String,
    },
}

impl Item {
    /// Seq used to order items.
    pub fn seq(&self) -> u64 {
        match self {
            Self::User { seq, .. }
            | Self::Bot { seq, .. }
            | Self::Notice { seq, .. }
            | Self::Summary { seq, .. } => *seq,
        }
    }
}

/// A message waiting for the running turn to end.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct QueuedItem {
    /// Seq of the `interject.queued` event; names the item.
    pub seq: u64,
    /// Time queued.
    pub at_ms: i64,
    /// What was said.
    pub text: String,
    /// Sent with "interject now" (it will stop the turn), not just queued.
    pub now: bool,
    /// Files sent with it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub attachments: Vec<Value>,
}

pub(crate) fn body(e: &Event) -> Value {
    serde_json::from_str(&e.data.body).unwrap_or(Value::Null)
}

/// The files listed in an event's body.
pub(crate) fn attachments_of(v: &Value) -> Vec<Value> {
    v.get("attachments")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

fn text_of(v: &Value) -> String {
    v.get("text")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

fn bot_item(seq: u64, at_ms: i64, turn_id: i64) -> Item {
    Item::Bot {
        turn_id,
        seq,
        end_seq: seq,
        at_ms,
        text: String::new(),
        status: Status::Running,
        interrupted: false,
        provider_id: None,
        model: None,
        duration_ms: None,
        input: None,
        output: None,
        error: None,
        notes: Vec::new(),
        speaker: None,
        nth: None,
        total: None,
        versions: Vec::new(),
        reactions: Vec::new(),
        looped: Box::default(),
    }
}

/// Put the turn that regenerates `old` in the place of `old`, which (with its
/// own earlier versions) becomes one of its versions. An answer that failed
/// without any text is not worth keeping.
fn regenerate(items: &mut [Item], at: usize, seq: u64, at_ms: i64, turn: i64) {
    let Some(slot) = items.get_mut(at) else {
        return;
    };
    let mut old = std::mem::replace(slot, bot_item(seq, at_ms, turn));
    let empty_failure = matches!(
        &old,
        Item::Bot { status: Status::Failed, text, .. } if text.is_empty()
    );
    let mut versions = match &mut old {
        Item::Bot { versions, .. } => std::mem::take(versions),
        _ => Vec::new(),
    };
    if !empty_failure {
        versions.push(old);
    }
    if let Some(Item::Bot { versions: v, .. }) = items.get_mut(at) {
        *v = versions;
    }
}

/// Project events (oldest first) into conversation items. Text deltas are
/// added up until the turn's `text.done` replaces them.
pub fn project(events: &[Event]) -> Vec<Item> {
    let mut items: Vec<Item> = Vec::new();
    let mut by_turn: HashMap<i64, usize> = HashMap::new();
    let mut reacted: Vec<(u64, String, bool)> = Vec::new();
    for e in events {
        if e.data.kind == "chat.reaction" {
            let b = body(e);
            let target = b.get("target_seq").and_then(Value::as_u64);
            let emoji = b.get("emoji").and_then(Value::as_str);
            let on = b.get("on").and_then(Value::as_bool).unwrap_or(true);
            if let (Some(t), Some(m)) = (target, emoji) {
                reacted.push((t, m.to_owned(), on));
            }
            continue;
        }
        if e.data.kind == "chat.user" {
            items.push(Item::User {
                seq: e.seq,
                at_ms: e.at_ms,
                text: text_of(&body(e)),
                client_id: e.data.client_id.clone(),
                attachments: attachments_of(&body(e)),
            });
            continue;
        }
        if e.data.kind == "context.summary" {
            items.push(Item::Summary {
                seq: e.seq,
                at_ms: e.at_ms,
                text: text_of(&body(e)),
            });
            continue;
        }
        if e.data.kind == "chat.notice" {
            items.push(Item::Notice {
                seq: e.seq,
                at_ms: e.at_ms,
                text: text_of(&body(e)),
            });
            continue;
        }
        let Some(turn) = e.data.turn_id else { continue };
        let old = Some(&e.data.kind)
            .filter(|k| *k == "turn.started")
            .and_then(|_| body(e).get("regenerates").and_then(Value::as_i64));
        if let Some(at) = old.and_then(|o| by_turn.remove(&o)) {
            regenerate(&mut items, at, e.seq, e.at_ms, turn);
            by_turn.insert(turn, at);
        }
        let at = *by_turn.entry(turn).or_insert_with(|| {
            items.push(bot_item(e.seq, e.at_ms, turn));
            items.len() - 1
        });
        if let Some(item) = items.get_mut(at) {
            if let Item::Bot { end_seq, .. } = item {
                *end_seq = e.seq;
            }
            apply(item, e);
        }
    }
    for (target, emoji, on) in &reacted {
        react(&mut items, *target, emoji, *on);
    }
    items
}

/// Put an emoji on (or take it off) the answer that starts at `target`,
/// looking in regenerated versions too.
fn react(items: &mut [Item], target: u64, emoji: &str, on: bool) {
    for item in items {
        let Item::Bot {
            seq,
            reactions,
            versions,
            ..
        } = item
        else {
            continue;
        };
        if *seq == target {
            let at = reactions.iter().position(|r| r == emoji);
            match (on, at) {
                (true, None) => reactions.push(emoji.to_owned()),
                (false, Some(n)) => {
                    reactions.remove(n);
                }
                _ => {}
            }
        }
        react(versions, target, emoji, on);
    }
}

fn apply(item: &mut Item, e: &Event) {
    if steps::apply(item, e) && e.data.kind != "turn.ended" {
        return;
    }
    let Item::Bot {
        text,
        status,
        interrupted,
        provider_id,
        model,
        duration_ms,
        input,
        output,
        error,
        notes,
        speaker,
        nth,
        total,
        ..
    } = item
    else {
        return;
    };
    let b = body(e);
    let num = |key: &str| b.get(key).and_then(Value::as_u64);
    match e.data.kind.as_str() {
        "turn.started" => {
            *provider_id = b.get("provider_id").and_then(Value::as_i64);
            *model = b.get("model").and_then(Value::as_str).map(str::to_owned);
            *speaker = b.get("speaker").and_then(Value::as_i64);
            let place = |k: &str| {
                b.get(k)
                    .and_then(Value::as_u64)
                    .and_then(|n| u32::try_from(n).ok())
            };
            *nth = place("nth");
            *total = place("total");
        }
        "text.delta" => text.push_str(&text_of(&b)),
        "text.done" => {
            *text = text_of(&b);
            *interrupted = b.get("interrupted").and_then(Value::as_bool) == Some(true);
        }
        "model.switched" => {
            if let Some(to) = b.get("to") {
                *provider_id = to.get("provider_id").and_then(Value::as_i64);
                *model = to.get("model").and_then(Value::as_str).map(str::to_owned);
            }
            notes.push(switch_note(&b));
        }
        "turn.note" => notes.push(text_of(&b)),
        "turn.ended" => {
            *status = match b.get("reason").and_then(Value::as_str) {
                Some("stopped") => Status::Stopped,
                Some("failed") => Status::Failed,
                Some("interrupted") => Status::Interrupted,
                _ => Status::Done,
            };
            *duration_ms = num("duration_ms");
            let usage = b.get("usage").cloned().unwrap_or(Value::Null);
            *input = usage.get("input").and_then(Value::as_u64);
            *output = usage.get("output").and_then(Value::as_u64);
            if *status == Status::Failed {
                *error = Some(Box::new(TurnError {
                    kind: b
                        .get("error_kind")
                        .and_then(Value::as_str)
                        .map(str::to_owned),
                    message: b
                        .get("message")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned(),
                }));
            }
        }
        _ => {}
    }
}

fn switch_note(b: &Value) -> String {
    let name = |side: &str| {
        let m = b.get(side);
        let text = |k: &str| m.and_then(|v| v.get(k)).and_then(Value::as_str);
        text("label").or(text("model")).unwrap_or("?").to_owned()
    };
    let reason = b.get("reason").and_then(Value::as_str).unwrap_or_default();
    anybot_core::coded(
        "note_switch_continue",
        &[
            ("to", &name("to")),
            ("from", &name("from")),
            ("reason", reason),
        ],
    )
}

/// Messages queued and neither cancelled nor sent, oldest first, from the
/// thread's `interject.*` events.
pub fn queue_of(events: &[Event]) -> Vec<QueuedItem> {
    let mut out: Vec<QueuedItem> = Vec::new();
    for e in events {
        match e.data.kind.as_str() {
            "interject.queued" => out.push(QueuedItem {
                seq: e.seq,
                at_ms: e.at_ms,
                text: text_of(&body(e)),
                now: body(e).get("now").and_then(Value::as_bool) == Some(true),
                attachments: attachments_of(&body(e)),
            }),
            "interject.cancelled" | "interject.promoted" => {
                let gone = body(e).get("queue_seq").and_then(Value::as_u64);
                out.retain(|q| Some(q.seq) != gone);
            }
            _ => {}
        }
    }
    out
}
