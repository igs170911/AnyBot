//! The kept view of a thread, brought up to date piece by piece, is the view projected whole.

use anybot_store::Event;
use proptest::prelude::*;
use serde_json::json;

use super::kept::view_of;
use super::{Item, project};
use crate::test_support::ev;

/// One event of a made-up thread: (kind, turn, body) from a few numbers.
fn event(seq: u64, pick: u8, n: u8, turn: i64, long: usize) -> Event {
    let id = format!("c{}", n % 4);
    let (kind, turn, body) = match pick % 11 {
        0 => ("chat.user", None, json!({ "text": format!("u{n}") })),
        1 => ("turn.started", Some(turn), json!({ "model": "m" })),
        2 => (
            "turn.started",
            Some(turn),
            json!({ "model": "m", "regenerates": turn - 1 }),
        ),
        3 => ("tool.call", Some(turn), json!({ "id": id, "name": "read" })),
        4 => (
            "tool.finished",
            Some(turn),
            json!({ "id": id, "outcome": "done", "text": "r".repeat(long) }),
        ),
        5 => ("text.done", Some(turn), json!({ "text": format!("a{n}") })),
        6 => ("turn.ended", Some(turn), json!({ "reason": "done" })),
        7 => (
            "chat.reaction",
            None,
            json!({ "target_seq": u64::from(n) % (seq + 1), "emoji": "x", "on": n.is_multiple_of(2) }),
        ),
        8 => ("chat.notice", None, json!({ "text": "n" })),
        9 => ("context.summary", None, json!({ "text": "s" })),
        _ => ("tool.started", Some(turn), json!({ "id": id })),
    };
    Event {
        seq,
        at_ms: 1000 + i64::try_from(seq).unwrap_or(0),
        data: ev(1, turn, kind, &body),
    }
}

fn shortened(events: &[Event]) -> Vec<Item> {
    let mut items = project(events);
    items.iter_mut().for_each(Item::shorten_results);
    items
}

proptest! {
    // INV-proj-2: a view brought up to date with only the events added since (at any cuts, from
    // any start) is the view projected whole from all of them; long results shortened the same way.
    #[test]
    fn a_view_brought_up_to_date_piece_by_piece_is_the_whole_view(
        raw in prop::collection::vec((any::<u8>(), any::<u8>(), 1i64..4, prop_oneof![Just(10usize), Just(900)]), 0..60),
        cuts in prop::collection::vec(0usize..60, 0..4),
        start in 0usize..60,
    ) {
        let events: Vec<Event> = raw
            .iter()
            .zip(1u64..)
            .map(|((p, n, t, l), seq)| event(seq, *p, *n, *t, *l))
            .collect();
        let mut cuts: Vec<usize> = cuts.into_iter().map(|c| c.min(events.len())).collect();
        cuts.sort_unstable();
        cuts.push(events.len());
        // the view may start anywhere (a page of the chat starts at a message)
        let from_at = start.min(events.len());
        let from = events.get(from_at).map_or(u64::MAX, |e| e.seq);
        let mut kept = None;
        for c in cuts {
            let v = view_of(kept.take(), 0, from, &events[from_at..c.max(from_at)]);
            prop_assert_eq!(v.proj.clone().finish(), shortened(&events[from_at..c.max(from_at)]));
            kept = Some(v);
        }
    }
}
