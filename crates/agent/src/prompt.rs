//! Building the model's messages from a Bot's instructions and a thread's history.

#[cfg(test)]
mod tests;

use anybot_provider::{Message, Part, Role};
use anybot_store::Event;
use serde_json::Value;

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
    if let Some(last) = out.last_mut()
        && last.role == role
    {
        last.content.push(Part::Text(text));
        return;
    }
    out.push(Message {
        role,
        content: vec![Part::Text(text)],
    });
}

/// The system message from `instructions`, then each user message and each
/// turn's final text in order. Messages of the same role in a row (a turn
/// that failed before answering) are kept as parts of one message.
pub fn build_messages(instructions: &str, events: &[Event]) -> Vec<Message> {
    build(instructions, events, None)
}

/// Like [`build_messages`] for one member of a group chat: its own earlier
/// answers are assistant messages, the other members' are user messages that
/// start with `【name】`, and the user's own words start with `【使用者】`.
pub(crate) fn build_group_messages(
    instructions: &str,
    events: &[Event],
    view: &GroupView<'_>,
) -> Vec<Message> {
    build(instructions, events, Some(view))
}

fn build(instructions: &str, events: &[Event], group: Option<&GroupView<'_>>) -> Vec<Message> {
    let mut out = Vec::new();
    if !instructions.trim().is_empty() {
        out.push(Message::text(Role::System, instructions));
    }
    for e in events {
        match e.data.kind.as_str() {
            "chat.user" => {
                if let Some(t) = text_of(e) {
                    // in a group the user's words are labelled like the members'
                    let t = if group.is_some() {
                        format!("【使用者】{t}")
                    } else {
                        t
                    };
                    push(&mut out, Role::User, t);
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
