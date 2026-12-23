//! The chat view as a projection of thread events.

mod bot;
#[cfg(test)]
mod invariants_tests;
mod kept;
#[cfg(test)]
mod kept_tests;
mod steps;
#[cfg(test)]
mod tests;

pub(crate) use kept::Views;
pub use steps::{Card, GoalVerdict, LoopView, ResumeTool, StepItem};

use std::collections::HashMap;

use bot::{apply, bot_item, imported, react, regenerate};

use anybot_store::Event;
use serde::Serialize;
use serde_json::{Value, json};
use ts_rs::TS;

/// How a Bot reply stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(rename = "TurnStatus")]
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct TurnError {
    /// Error kind name, e.g. `quota_exceeded`.
    pub kind: Option<String>,
    /// Short message for the user.
    pub message: String,
}

/// The Bot that put a question into a conversation (`ask_bot`, FR-ask-3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(rename = "AskedBy")]
pub struct AskedBy {
    /// The Bot that asked.
    pub bot_id: i64,
    /// Its name when it asked.
    pub name: String,
    /// The conversation it asked from.
    pub thread_id: i64,
    /// Its turn that made the call.
    pub turn_id: i64,
    /// An event of that call in its conversation, to scroll back to; absent in old questions.
    #[ts(optional = nullable)]
    pub seq: Option<u64>,
}

/// Whether a turn at work read the message (see [`Item::User`]).
fn said_meanwhile(b: &Value) -> bool {
    b.get("interjected").and_then(Value::as_bool) == Some(true)
}

fn asked_by_of(b: &Value) -> Option<AskedBy> {
    let a = b.get("asked_by")?;
    Some(AskedBy {
        bot_id: a.get("bot_id")?.as_i64()?,
        name: a
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        thread_id: a.get("thread_id")?.as_i64()?,
        turn_id: a.get("turn_id")?.as_i64()?,
        seq: a.get("seq").and_then(Value::as_u64),
    })
}

/// One entry of the conversation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(rename = "ChatItem")]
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
        #[ts(optional = nullable)]
        client_id: Option<String>,
        /// Said while a turn was working (or to the card it waited at): that turn read it, so it
        /// is not a message waiting for an answer of its own.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        #[ts(optional, as = "Option<bool>")]
        interjected: bool,
        /// Files sent with it: `{id, name, bytes, image, mime}` each.
        #[ts(type = "AttachmentInfo[]")]
        attachments: Vec<Value>,
        /// The memory found for it, best first, each with why (FR-mem-29); empty when none.
        #[ts(type = "MemoryUse[]")]
        memory: Vec<Value>,
        /// The Bot that asked this one (`ask_bot`): the message is its question.
        #[ts(optional = nullable)]
        asked_by: Option<AskedBy>,
        /// Emoji the Bot put on this message (FR-chat-18), in the order it added them.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[ts(optional, as = "Option<Vec<String>>")]
        bot_reactions: Vec<String>,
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
        /// Deterministic task assessment from `turn.ended`, when present (INV-rule-3).
        #[serde(skip_serializing_if = "Option::is_none")]
        #[ts(optional = nullable)]
        assessment: Option<String>,
        /// Whether the text was cut short.
        interrupted: bool,
        /// What the model said, when the rules changed it (09-2, FR-rule-6).
        #[ts(optional = nullable)]
        original: Option<String>,
        /// Service used last.
        #[ts(optional = nullable)]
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
        #[ts(as = "Option<TurnError>")]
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
        #[ts(type = "Array<Extract<ChatItem, { kind: \"bot\" }>>")]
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
    /// What the background tidying wrote into memory after a conversation (a margin note).
    Margin {
        /// Seq of the event.
        seq: u64,
        /// Time, milliseconds since the Unix epoch.
        at_ms: i64,
        /// Each note written, with what it was before (FR-mem-27).
        #[ts(type = "MarginNote[]")]
        items: Vec<Value>,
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
            | Self::Margin { seq, .. }
            | Self::Summary { seq, .. } => *seq,
        }
    }

    /// Keep only the start of each long tool result, here and in the answers it replaced.
    pub fn shorten_results(&mut self) {
        if let Self::Bot {
            looped, versions, ..
        } = self
        {
            looped.shorten_results();
            versions.iter_mut().for_each(Self::shorten_results);
        }
    }
}

/// A message waiting for the running turn to end.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(rename = "QueuedMessage")]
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
    #[ts(type = "AttachmentInfo[]")]
    pub attachments: Vec<Value>,
    /// The workflow open beside the chat when it was sent (FR-wf-22).
    #[serde(skip)]
    #[ts(skip)]
    pub canvas: Option<Value>,
    /// Sent from live voice chat (memory kept, tools omitted).
    #[serde(skip)]
    #[ts(skip)]
    pub voice: bool,
}

impl QueuedItem {
    /// What the event of the message carries: its words and what goes along with them.
    pub(crate) fn body(&self) -> Value {
        let mut body = json!({ "text": self.text });
        if !self.attachments.is_empty() {
            body["attachments"] = json!(self.attachments);
        }
        if let Some(c) = &self.canvas {
            body["canvas"] = c.clone();
        }
        if self.voice {
            body["voice"] = json!(true);
        }
        body
    }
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

/// Project events (oldest first) into conversation items. Text deltas are
/// added up until the turn's `text.done` replaces them.
pub fn project(events: &[Event]) -> Vec<Item> {
    let mut p = Projector::default();
    events.iter().for_each(|e| p.push(e));
    p.finish()
}

/// [`project`] one event at a time: what has been pushed so far, kept to go on with later.
#[derive(Debug, Clone, Default)]
pub(crate) struct Projector {
    items: Vec<Item>,
    by_turn: HashMap<i64, usize>,
    reacted: Vec<(u64, String, bool)>,
    carried: Vec<(u64, Vec<Value>)>,
}

impl Projector {
    /// Add the next event (newer than all pushed before).
    pub(crate) fn push(&mut self, e: &Event) {
        let items = &mut self.items;
        match e.data.kind.as_str() {
            "chat.reaction" => {
                let b = body(e);
                let target = b.get("target_seq").and_then(Value::as_u64);
                let emoji = b.get("emoji").and_then(Value::as_str);
                let on = b.get("on").and_then(Value::as_bool).unwrap_or(true);
                if let (Some(t), Some(m)) = (target, emoji) {
                    self.reacted.push((t, m.to_owned(), on));
                }
            }
            "chat.user" => items.push(Item::User {
                seq: e.seq,
                at_ms: e.at_ms,
                text: text_of(&body(e)),
                client_id: e.data.client_id.clone(),
                interjected: said_meanwhile(&body(e)),
                attachments: attachments_of(&body(e)),
                memory: Vec::new(),
                asked_by: asked_by_of(&body(e)),
                bot_reactions: Vec::new(),
            }),
            "memory.carried" => self.carried.extend(carried_of(e)),
            "memory.noted" => items.extend(margin_of(e)),
            "context.summary" => items.push(Item::Summary {
                seq: e.seq,
                at_ms: e.at_ms,
                text: text_of(&body(e)),
            }),
            "chat.imported" => items.push(imported(e)),
            "chat.notice" => items.push(Item::Notice {
                seq: e.seq,
                at_ms: e.at_ms,
                text: text_of(&body(e)),
            }),
            _ => self.push_turn(e),
        }
    }

    /// An event of a turn: onto the Bot item of its turn.
    fn push_turn(&mut self, e: &Event) {
        let Some(turn) = e.data.turn_id else { return };
        let (items, by_turn) = (&mut self.items, &mut self.by_turn);
        let old = Some(&e.data.kind)
            .filter(|k| *k == "turn.started")
            .and_then(|_| body(e).get("regenerates").and_then(Value::as_i64));
        if let Some(at) = old.and_then(|o| by_turn.remove(&o)) {
            regenerate(items, at, e.seq, e.at_ms, turn);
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

    /// The items so far, without the reactions and the memory found (put on by [`Self::finish`]).
    pub(crate) fn items(&self) -> &[Item] {
        &self.items
    }

    /// Keep only the start of every long tool result (what a page of the chat shows).
    pub(crate) fn shorten_results(&mut self) {
        self.items.iter_mut().for_each(Item::shorten_results);
    }

    /// The items: what was pushed, with the reactions and the memory found put on them.
    pub(crate) fn finish(mut self) -> Vec<Item> {
        for (target, emoji, on) in &self.reacted {
            react(&mut self.items, *target, emoji, *on);
        }
        show_memory(&mut self.items, self.carried);
        self.items
    }
}

/// The margin note a `memory.noted` event makes, when it wrote something.
fn margin_of(e: &Event) -> Option<Item> {
    let items = body(e).get("items")?.as_array()?.clone();
    (!items.is_empty()).then_some(Item::Margin {
        seq: e.seq,
        at_ms: e.at_ms,
        items,
    })
}

/// The message a `memory.carried` event is about and the chunks it kept.
fn carried_of(e: &Event) -> Option<(u64, Vec<Value>)> {
    let b = body(e);
    let found = b.get("items")?.as_array()?;
    Some((b.get("seq")?.as_u64()?, found.clone()))
}

/// Put the memory found for each message on it.
fn show_memory(items: &mut [Item], carried: Vec<(u64, Vec<Value>)>) {
    for (seq, found) in carried {
        for item in &mut *items {
            if let Item::User { seq: s, memory, .. } = item
                && *s == seq
            {
                memory.clone_from(&found);
            }
        }
    }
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
                canvas: body(e).get("canvas").filter(|c| c.is_object()).cloned(),
                voice: body(e).get("voice").and_then(Value::as_bool) == Some(true),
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
