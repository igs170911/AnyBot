//! Building the model's messages from a Bot's instructions and a thread's history.

mod attach;
#[cfg(test)]
mod tests;

pub(crate) use attach::{Files, rejects_images, without_images};

use anybot_provider::{Message, Part, Role};
use anybot_store::Event;
use serde_json::Value;

use crate::projection::attachments_of;

/// Who is speaking in a group chat, and the names of everyone in it.
pub(crate) struct GroupView<'a> {
    /// The Bot the messages are built for.
    pub me: i64,
    /// Members as `(id, name)`.
    pub names: &'a [(i64, String)],
}

impl GroupView<'_> {
    fn name_of(&self, id: i64) -> &str {
        self.names
            .iter()
            .find(|(i, _)| *i == id)
            .map_or("?", |(_, n)| n.as_str())
    }
}

fn text_of(e: &Event) -> Option<String> {
    let v: Value = serde_json::from_str(&e.data.body).ok()?;
    let t = v.get("text")?.as_str()?;
    (!t.trim().is_empty()).then(|| t.to_owned())
}

fn speaker_of(e: &Event) -> Option<i64> {
    serde_json::from_str::<Value>(&e.data.body)
        .ok()?
        .get("speaker")?
        .as_i64()
}

fn push(out: &mut Vec<Message>, role: Role, text: String) {
    push_parts(out, role, vec![Part::Text(text)]);
}

fn push_parts(out: &mut Vec<Message>, role: Role, parts: Vec<Part>) {
    if let Some(last) = out.last_mut()
        && last.role == role
    {
        last.content.extend(parts);
        return;
    }
    out.push(Message {
        role,
        content: parts,
    });
}

/// A user message: its words (if any), then what its files become.
fn user_parts(e: &Event, files: &Files) -> Vec<Part> {
    let mut parts: Vec<Part> = text_of(e).into_iter().map(Part::Text).collect();
    let body: Value = serde_json::from_str(&e.data.body).unwrap_or(Value::Null);
    for a in attachments_of(&body) {
        parts.extend(attach::parts_for(&a, files));
    }
    parts
}

/// The system message from `instructions`, then each user message and each
/// turn's final text in order. Messages of the same role in a row (a turn
/// that failed before answering) are kept as parts of one message.
pub fn build_messages(instructions: &str, events: &[Event]) -> Vec<Message> {
    build(instructions, events, None, &Files::new())
}

/// [`build_messages`] with the bytes of the files the messages came with.
pub(crate) fn build_messages_with(
    instructions: &str,
    events: &[Event],
    files: &Files,
) -> Vec<Message> {
    build(instructions, events, None, files)
}

/// Like [`build_messages`] for one member of a group chat: its own earlier
/// answers are assistant messages, the other members' are user messages that
/// start with `【name】`.
pub(crate) fn build_group_messages(
    instructions: &str,
    events: &[Event],
    view: &GroupView<'_>,
    files: &Files,
) -> Vec<Message> {
    build(instructions, events, Some(view), files)
}

fn build(
    instructions: &str,
    events: &[Event],
    group: Option<&GroupView<'_>>,
    files: &Files,
) -> Vec<Message> {
    let mut out = Vec::new();
    if !instructions.trim().is_empty() {
        out.push(Message::text(Role::System, instructions));
    }
    for e in events {
        match e.data.kind.as_str() {
            "chat.user" => {
                let parts = user_parts(e, files);
                if !parts.is_empty() {
                    push_parts(&mut out, Role::User, parts);
                }
            }
            "text.done" => {
                let Some(t) = text_of(e) else { continue };
                match (group, speaker_of(e)) {
                    (Some(g), Some(who)) if who != g.me => {
                        push(&mut out, Role::User, format!("【{}】{t}", g.name_of(who)));
                    }
                    _ => push(&mut out, Role::Assistant, t),
                }
            }
            _ => {}
        }
    }
    out
}
