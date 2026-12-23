//! One Bot answer of the projection: how each event of its turn changes it,
//! a regenerated answer taking the old one's place, and reactions on it.

use anybot_store::Event;
use serde_json::Value;

use super::{Item, Status, TurnError, body, steps, text_of};

pub(super) fn bot_item(seq: u64, at_ms: i64, turn_id: i64) -> Item {
    Item::Bot {
        turn_id,
        seq,
        end_seq: seq,
        at_ms,
        text: String::new(),
        status: Status::Running,
        assessment: None,
        interrupted: false,
        original: None,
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

/// A message brought from the old version (wiki 22): the person's words or a
/// finished reply at its own time, the tools it used as small notes above it.
/// A reply's turn id is its negated seq, so it never meets a real turn.
pub(super) fn imported(e: &Event) -> Item {
    let b = body(e);
    let at = b.get("at").and_then(Value::as_i64).unwrap_or(e.at_ms);
    let words = text_of(&b);
    if b.get("role").and_then(Value::as_str) == Some("user") {
        return Item::User {
            seq: e.seq,
            at_ms: at,
            text: words,
            client_id: None,
            interjected: false,
            attachments: Vec::new(),
            memory: Vec::new(),
            asked_by: None,
            bot_reactions: Vec::new(),
        };
    }
    let mut item = bot_item(e.seq, at, -i64::try_from(e.seq).unwrap_or(0));
    if let Item::Bot {
        text,
        status,
        notes,
        ..
    } = &mut item
    {
        *text = words;
        *status = Status::Done;
        *notes = b
            .get("tools")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(|line| anybot_core::coded("import_used", &[("what", line)]))
            .collect();
    }
    item
}

/// Put the turn that regenerates `old` in the place of `old`, which (with its
/// own earlier versions) becomes one of its versions. An answer that failed
/// without any text is not worth keeping.
pub(super) fn regenerate(items: &mut [Item], at: usize, seq: u64, at_ms: i64, turn: i64) {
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

fn toggle(list: &mut Vec<String>, emoji: &str, on: bool) {
    let at = list.iter().position(|r| r == emoji);
    match (on, at) {
        (true, None) => list.push(emoji.to_owned()),
        (false, Some(n)) => {
            list.remove(n);
        }
        _ => {}
    }
}

/// Put an emoji on (or take it off) the answer that starts at `target` (or the
/// message of the person, for the Bot's),
/// looking in regenerated versions too.
pub(super) fn react(items: &mut [Item], target: u64, emoji: &str, on: bool) {
    for item in items {
        if let Item::User {
            seq, bot_reactions, ..
        } = item
        {
            if *seq == target {
                toggle(bot_reactions, emoji, on);
            }
            continue;
        }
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
            toggle(reactions, emoji, on);
        }
        react(versions, target, emoji, on);
    }
}

pub(super) fn apply(item: &mut Item, e: &Event) {
    if steps::apply(item, e) && e.data.kind != "turn.ended" {
        return;
    }
    let Item::Bot {
        text,
        status,
        assessment,
        interrupted,
        original,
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
            *original = b.get("original").and_then(Value::as_str).map(str::to_owned);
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
            *assessment = b
                .get("assessment")
                .and_then(Value::as_str)
                .map(str::to_owned);
            *duration_ms = num("duration_ms");
            let usage = b.get("usage").cloned().unwrap_or(Value::Null);
            *input = usage.get("input").and_then(Value::as_u64);
            *output = usage.get("output").and_then(Value::as_u64);
            if *status == Status::Failed {
                *error = Some(Box::new(turn_error_of(&b)));
            }
        }
        _ => {}
    }
}

fn turn_error_of(b: &Value) -> TurnError {
    TurnError {
        kind: b
            .get("error_kind")
            .and_then(Value::as_str)
            .map(str::to_owned),
        message: b
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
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

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{bot_item, react, switch_note};
    use crate::projection::Item;

    #[test]
    fn a_switch_note_names_both_models_by_label_first() {
        let b = json!({
            "from": { "model": "a" },
            "to": { "model": "b", "label": "B・svc" },
            "reason": "quota",
        });
        let note = switch_note(&b);
        assert!(note.contains("B・svc") && note.contains("\"from\":\"a\""));
    }

    // FR-chat-18
    #[test]
    fn the_bot_reacts_on_the_message_of_the_person() {
        let mut items = vec![Item::User {
            seq: 3,
            at_ms: 0,
            text: "嗨".into(),
            client_id: None,
            interjected: false,
            attachments: Vec::new(),
            memory: Vec::new(),
            asked_by: None,
            bot_reactions: Vec::new(),
        }];
        react(&mut items, 3, "👍", true);
        react(&mut items, 3, "👍", true);
        react(&mut items, 4, "🎉", true);
        let Item::User { bot_reactions, .. } = &items[0] else {
            unreachable!()
        };
        assert_eq!(bot_reactions, &vec!["👍".to_owned()]);
    }

    #[test]
    fn reactions_toggle_on_the_answer_and_its_versions() {
        let mut old = bot_item(5, 0, 1);
        let mut items = vec![bot_item(9, 0, 2)];
        if let Item::Bot { versions, .. } = &mut items[0] {
            versions.push(std::mem::replace(&mut old, bot_item(0, 0, 0)));
        }
        react(&mut items, 5, "x", true);
        react(&mut items, 9, "y", true);
        react(&mut items, 9, "y", false);
        let Item::Bot {
            reactions,
            versions,
            ..
        } = &items[0]
        else {
            unreachable!()
        };
        assert!(reactions.is_empty());
        let Item::Bot { reactions: r, .. } = &versions[0] else {
            unreachable!()
        };
        assert_eq!(r, &vec!["x".to_owned()]);
    }
}
