//! Tests of the chat projection.

use anybot_store::Event;
use serde_json::{Value, json};

use super::{Item, Status, project, queue_of};
use crate::test_support::ev;

fn stored(seq: u64, turn: Option<i64>, kind: &str, body: &Value) -> Event {
    Event {
        seq,
        at_ms: 1000 + i64::try_from(seq).unwrap(),
        data: ev(1, turn, kind, body),
    }
}

#[test]
fn messages_are_projected_from_events() {
    let events = vec![
        stored(1, None, "chat.user", &json!({ "text": "問" })),
        stored(
            2,
            Some(1),
            "turn.started",
            &json!({ "provider_id": 3, "model": "a" }),
        ),
        stored(
            3,
            Some(1),
            "model.switched",
            &json!({
                "from": { "provider_id": 3, "model": "a" },
                "to": { "provider_id": 4, "model": "b" },
                "reason": "金鑰不能用"
            }),
        ),
        stored(
            4,
            Some(1),
            "text.done",
            &json!({ "text": "答", "interrupted": false }),
        ),
        stored(
            5,
            Some(1),
            "turn.ended",
            &json!({
                "reason": "done", "duration_ms": 1500,
                "usage": { "input": 10, "output": 20 }
            }),
        ),
        stored(6, None, "chat.user", &json!({ "text": "再問" })),
        stored(
            7,
            Some(2),
            "turn.started",
            &json!({ "provider_id": 4, "model": "b" }),
        ),
        stored(8, Some(2), "text.delta", &json!({ "text": "半" })),
        stored(9, Some(2), "text.delta", &json!({ "text": "句" })),
    ];
    let items = project(&events);
    assert_eq!(items.len(), 4);
    assert!(matches!(&items[0], Item::User { text, .. } if text == "問"));
    match &items[1] {
        Item::Bot {
            text,
            status,
            model,
            duration_ms,
            input,
            output,
            notes,
            seq,
            ..
        } => {
            assert_eq!(text, "答");
            assert_eq!(*status, Status::Done);
            assert_eq!(model.as_deref(), Some("b"));
            assert_eq!(*duration_ms, Some(1500));
            assert_eq!((*input, *output), (Some(10), Some(20)));
            assert!(notes[0].contains("note_switch_continue") && notes[0].contains("\"to\":\"b\""));
            assert_eq!(*seq, 2);
        }
        other => unreachable!("{other:?}"),
    }
    match &items[3] {
        Item::Bot { text, status, .. } => {
            assert_eq!(text, "半句");
            assert_eq!(*status, Status::Running);
        }
        other => unreachable!("{other:?}"),
    }
}

#[test]
fn failed_and_stopped_turns_keep_their_state() {
    let events = vec![
        stored(
            1,
            Some(1),
            "text.done",
            &json!({ "text": "半", "interrupted": true }),
        ),
        stored(
            2,
            Some(1),
            "turn.ended",
            &json!({ "reason": "stopped", "usage": {} }),
        ),
        stored(
            3,
            Some(2),
            "turn.ended",
            &json!({
                "reason": "failed", "error_kind": "quota_exceeded", "message": "額度用完了"
            }),
        ),
    ];
    let items = project(&events);
    assert!(matches!(
        &items[0],
        Item::Bot {
            status: Status::Stopped,
            interrupted: true,
            ..
        }
    ));
    match &items[1] {
        Item::Bot {
            status: Status::Failed,
            error: Some(e),
            ..
        } => {
            assert_eq!(e.kind.as_deref(), Some("quota_exceeded"));
            assert_eq!(e.message, "額度用完了");
        }
        other => unreachable!("{other:?}"),
    }
}

#[test]
fn queue_drops_cancelled_and_promoted() {
    let events = vec![
        stored(1, None, "interject.queued", &json!({ "text": "a" })),
        stored(2, None, "interject.queued", &json!({ "text": "b" })),
        stored(3, None, "interject.queued", &json!({ "text": "c" })),
        stored(4, None, "interject.cancelled", &json!({ "queue_seq": 1 })),
        stored(5, None, "interject.promoted", &json!({ "queue_seq": 3 })),
    ];
    let q = queue_of(&events);
    assert_eq!(q.len(), 1);
    assert_eq!((q[0].seq, q[0].text.as_str()), (2, "b"));
}

fn answered(seq: u64, turn: i64, text: &str) -> Vec<Event> {
    vec![
        stored(seq, Some(turn), "turn.started", &json!({})),
        stored(seq + 1, Some(turn), "text.done", &json!({ "text": text })),
        stored(
            seq + 2,
            Some(turn),
            "turn.ended",
            &json!({ "reason": "done" }),
        ),
    ]
}

#[test]
fn regenerate_makes_versions() {
    let mut events = vec![stored(1, None, "chat.user", &json!({ "text": "問" }))];
    events.extend(answered(2, 1, "一"));
    events.push(stored(5, None, "chat.notice", &json!({ "text": "提醒" })));
    events.push(stored(
        6,
        Some(2),
        "turn.started",
        &json!({ "regenerates": 1 }),
    ));
    events.push(stored(7, Some(2), "text.delta", &json!({ "text": "二" })));
    let items = project(&events);
    // the new answer stands where the old one stood, the notice stays after it
    assert_eq!(items.len(), 3);
    match &items[1] {
        Item::Bot {
            turn_id,
            text,
            versions,
            status,
            ..
        } => {
            assert_eq!((*turn_id, text.as_str()), (2, "二"));
            assert_eq!(*status, Status::Running);
            assert!(matches!(&versions[..], [Item::Bot { text, .. }] if text == "一"));
        }
        other => unreachable!("{other:?}"),
    }
    assert!(matches!(items[2], Item::Notice { .. }));
}

#[test]
fn failed_without_text_is_not_kept() {
    let events = vec![
        stored(1, None, "chat.user", &json!({ "text": "問" })),
        stored(2, Some(1), "turn.started", &json!({})),
        stored(
            3,
            Some(1),
            "turn.ended",
            &json!({ "reason": "failed", "message": "壞了" }),
        ),
        stored(4, Some(2), "turn.started", &json!({ "regenerates": 1 })),
    ];
    match &project(&events)[1] {
        Item::Bot {
            turn_id, versions, ..
        } => {
            assert_eq!(*turn_id, 2);
            assert!(versions.is_empty());
        }
        other => unreachable!("{other:?}"),
    }
}

fn reaction(seq: u64, target: u64, emoji: &str, on: bool) -> Event {
    stored(
        seq,
        None,
        "chat.reaction",
        &json!({ "target_seq": target, "emoji": emoji, "on": on }),
    )
}

fn reactions_of(item: &Item) -> Vec<String> {
    match item {
        Item::Bot { reactions, .. } => reactions.clone(),
        other => unreachable!("{other:?}"),
    }
}

#[test]
fn reactions_are_folded_from_events_and_stay_with_their_version() {
    let events = vec![
        stored(1, None, "chat.user", &json!({ "text": "問" })),
        stored(2, Some(1), "turn.started", &json!({})),
        stored(3, Some(1), "text.done", &json!({ "text": "一" })),
        reaction(4, 2, "👍", true),
        reaction(5, 2, "🎉", true),
        reaction(6, 2, "👍", false),
        stored(7, Some(2), "turn.started", &json!({ "regenerates": 1 })),
        reaction(8, 7, "❤️", true),
    ];
    let items = project(&events);
    assert_eq!(items.len(), 2, "a reaction is not a message");
    assert_eq!(reactions_of(&items[1]), vec!["❤️"]);
    match &items[1] {
        Item::Bot { versions, .. } => assert_eq!(reactions_of(&versions[0]), vec!["🎉"]),
        other => unreachable!("{other:?}"),
    }
}

// FR-mem-29
#[test]
fn the_memory_found_for_a_message_is_shown_on_it() {
    let events = vec![
        stored(1, None, "chat.user", &json!({ "text": "合約" })),
        stored(
            2,
            None,
            "memory.carried",
            &json!({ "seq": 1, "text": "x", "items": [{ "note_id": 7, "title": "合約", "place": 1 }] }),
        ),
        stored(3, None, "chat.user", &json!({ "text": "別的" })),
        stored(4, None, "memory.carried", &json!({ "seq": 3, "text": "" })),
    ];
    let items = project(&events);
    assert!(
        matches!(&items[0], Item::User { memory, .. } if memory.len() == 1 && memory[0]["note_id"] == 7)
    );
    assert!(matches!(&items[1], Item::User { memory, .. } if memory.is_empty()));
}

// FR-mem-27
#[test]
fn what_the_tidying_wrote_is_a_margin_note_and_an_empty_one_is_not() {
    let events = vec![
        stored(1, None, "chat.user", &json!({ "text": "我換電話了" })),
        stored(
            2,
            None,
            "memory.noted",
            &json!({ "items": [{ "note_id": 3, "title": "王小明", "action": "update",
                "version": 5, "before": 4, "text": "電話 0912" }] }),
        ),
        stored(3, None, "memory.noted", &json!({ "items": [] })),
    ];
    let items = project(&events);
    assert_eq!(items.len(), 2);
    assert!(matches!(&items[1], Item::Margin { items, .. } if items[0]["title"] == "王小明"));
}

// wiki 22: an imported message shows as an ordinary bubble at its own time
#[test]
fn imported_messages_are_bubbles_at_their_own_time() {
    let events = vec![
        stored(
            1,
            None,
            "chat.imported",
            &json!({ "role": "user", "text": "hi", "at": 77 }),
        ),
        stored(
            2,
            None,
            "chat.imported",
            &json!({ "role": "bot", "text": "hello", "at": 88, "tools": ["browser: open x"] }),
        ),
    ];
    let items = project(&events);
    assert!(matches!(&items[0], Item::User { at_ms: 77, text, .. } if text == "hi"));
    let Item::Bot {
        turn_id,
        at_ms,
        text,
        status,
        notes,
        ..
    } = &items[1]
    else {
        panic!("bot item")
    };
    assert_eq!(
        (*turn_id, *at_ms, text.as_str(), *status),
        (-2, 88, "hello", Status::Done)
    );
    assert_eq!(notes.len(), 1);
    assert!(notes[0].contains("import_used") && notes[0].contains("browser: open x"));
}
