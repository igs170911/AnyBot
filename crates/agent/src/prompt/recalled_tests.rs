//! Tests of what memory each message tells: once while it is seen, again when it no longer is.

use std::collections::HashSet;

use anybot_store::Event;
use proptest::prelude::*;
use serde_json::{Value, json};

use super::super::build_messages;
use super::*;
use crate::test_support::ev;

fn stored(seq: u64, kind: &str, body: &Value) -> Event {
    Event {
        seq,
        at_ms: 0,
        data: ev(1, Some(1), kind, body),
    }
}

/// A chunk in one of its versions, found on some day.
fn piece((chunk, version): (u8, u8), day: usize) -> Value {
    json!({ "id": format!("{chunk}"), "head": format!("〔筆記{chunk}〕{day} 天前"),
        "body": format!("內容{chunk}版{version}") })
}

/// Each message with what was found for it, then a summary that keeps the messages from `keep` on.
fn log(found: &[Vec<(u8, u8)>], keep: Option<usize>) -> Vec<Event> {
    let mut out = Vec::new();
    for (i, f) in found.iter().enumerate() {
        let seq = out.len() as u64 + 1;
        out.push(stored(
            seq,
            "chat.user",
            &json!({ "text": format!("第{i}句") }),
        ));
        let mut seen = HashSet::new();
        let pieces: Vec<Value> = f
            .iter()
            .filter(|p| seen.insert(p.0))
            .map(|p| piece(*p, i))
            .collect();
        let b = json!({ "seq": seq, "pieces": pieces, "items": [] });
        out.push(stored(seq + 1, "memory.carried", &b));
    }
    if let Some(k) = keep {
        let b = json!({ "text": "摘要", "keep_from_seq": k * 2 + 1, "recent_user": [] });
        out.push(stored(out.len() as u64 + 1, "context.summary", &b));
    }
    out
}

fn prompt(events: &[Event]) -> String {
    let texts: Vec<String> = build_messages("", events)[1..]
        .iter()
        .map(anybot_provider::Message::text_joined)
        .collect();
    texts.join("\n")
}

proptest! {
    // INV-mem-5
    #[test]
    fn what_was_found_for_the_messages_in_sight_is_there_exactly_once(
        found in proptest::collection::vec(
            proptest::collection::vec((0u8..5, 0u8..2), 0..5), 1..6),
        keep in proptest::option::of(0usize..6),
    ) {
        let keep = keep.map(|k| k.min(found.len() - 1));
        let events = log(&found, keep);
        let text = prompt(&events);
        for chunk in 0..5u8 {
            for version in 0..2u8 {
                let wanted = found[keep.unwrap_or(0)..].iter().any(|f| {
                    f.iter().find(|p| p.0 == chunk) == Some(&(chunk, version))
                });
                let n = text.matches(&format!("內容{chunk}版{version}")).count();
                prop_assert_eq!(n, usize::from(wanted), "chunk {} version {}", chunk, version);
            }
        }
    }

    // INV-mem-5: what is added to a running turn is what the prompt built again has
    #[test]
    fn a_message_read_while_the_bot_works_tells_what_the_prompt_built_later_says(
        found in proptest::collection::vec(
            proptest::collection::vec((0u8..4, 0u8..2), 0..4), 1..5),
        keep in proptest::option::of(0usize..5),
    ) {
        let keep = keep.map(|k| k.min(found.len() - 1));
        let events = log(&found, keep);
        let last = found.len() as u64 * 2 - 1;
        let told = memory_told(&events, last);
        let said = build_messages("", &events);
        let tail = said.last().unwrap().text_joined();
        let tail = tail.split(&format!("第{}句", found.len() - 1)).last().unwrap();
        prop_assert_eq!(tail.contains("〔和這則訊息有關的記憶〕"), !told.is_empty());
        prop_assert!(tail.contains(&told));
    }
}

#[test]
fn an_event_from_before_the_pieces_were_kept_apart_is_told_whole() {
    let old = |seq: u64, of: u64| {
        let b = json!({ "seq": of, "text": "〔合約〕三月到期", "items": [] });
        stored(seq, "memory.carried", &b)
    };
    let events = [
        stored(1, "chat.user", &json!({ "text": "一" })),
        old(2, 1),
        stored(3, "chat.user", &json!({ "text": "二" })),
        old(4, 3),
    ];
    assert_eq!(prompt(&events).matches("三月到期").count(), 2);
    assert_eq!(memory_told(&events, 3), "〔合約〕三月到期");
    assert_eq!(memory_told(&events[..1], 1), "");
}
