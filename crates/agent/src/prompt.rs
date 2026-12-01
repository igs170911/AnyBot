//! Building the model's messages from a Bot's instructions and a thread's history.

#[cfg(test)]
mod tests;

use anybot_provider::{Message, Part, Role};
use anybot_store::Event;
use serde_json::Value;

fn text_of(e: &Event) -> Option<String> {
    let v: Value = serde_json::from_str(&e.data.body).ok()?;
    let t = v.get("text")?.as_str()?;
    (!t.trim().is_empty()).then(|| t.to_owned())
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
    let mut out = Vec::new();
    if !instructions.trim().is_empty() {
        out.push(Message::text(Role::System, instructions));
    }
    for e in events {
        match e.data.kind.as_str() {
            "chat.user" => {
                if let Some(t) = text_of(e) {
                    push(&mut out, Role::User, t);
                }
            }
            "text.done" => {
                if let Some(t) = text_of(e) {
                    push(&mut out, Role::Assistant, t);
                }
            }
            _ => {}
        }
    }
    out
}
