//! Tells the model which files it handed over were looked at since its last turn (FR-out-3).

use anybot_provider::{Message, Part, Role};
use anybot_store::Event;
use serde_json::Value;

/// A note naming the files the person opened or downloaded since the last
/// turn ended, if there are any.
pub(crate) fn viewed_note(history: &[Event]) -> Option<String> {
    let last_end = history
        .iter()
        .rev()
        .find(|e| e.data.kind == "turn.ended")
        .map_or(0, |e| e.seq);
    let mut names: Vec<String> = Vec::new();
    for e in history
        .iter()
        .filter(|e| e.seq > last_end && e.data.kind == "file.viewed")
    {
        let b: Value = serde_json::from_str(&e.data.body).unwrap_or(Value::Null);
        if let Some(n) = b.get("name").and_then(Value::as_str)
            && !names.iter().any(|x| x == n)
        {
            names.push(n.to_owned());
        }
    }
    if names.is_empty() {
        return None;
    }
    Some(format!(
        "（系統提醒：你交給使用者的檔案已經被看過了：{}）",
        names.join("、")
    ))
}

/// Add the note to the last message of the person.
pub(crate) fn add_viewed_note(messages: &mut [Message], history: &[Event]) {
    let Some(note) = viewed_note(history) else {
        return;
    };
    if let Some(m) = messages.iter_mut().rev().find(|m| m.role == Role::User) {
        m.content.push(Part::Text(note));
    }
}

#[cfg(test)]
mod tests {
    use anybot_store::{Event, NewEvent};

    use super::viewed_note;

    fn ev(seq: u64, kind: &str, body: &str) -> Event {
        Event {
            seq,
            at_ms: 0,
            data: NewEvent::new(kind, "user", body),
        }
    }

    // FR-out-3
    #[test]
    fn only_views_after_the_last_turn_count_and_each_name_once() {
        let h = [
            ev(1, "file.viewed", r#"{"name":"old.pdf"}"#),
            ev(2, "turn.ended", "{}"),
            ev(3, "file.viewed", r#"{"name":"a.pdf"}"#),
            ev(4, "file.viewed", r#"{"name":"a.pdf"}"#),
            ev(5, "file.viewed", r#"{"name":"b.png"}"#),
        ];
        let note = viewed_note(&h).unwrap();
        assert!(note.contains("a.pdf、b.png") && !note.contains("old.pdf"));
        assert!(viewed_note(&h[..2]).is_none());
    }
}
