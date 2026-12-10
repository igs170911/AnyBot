//! Property tests of the projection invariants (docs/INVARIANTS.md, INV-proj-*, INV-turn-*).

use anybot_store::Event;
use proptest::prelude::*;
use serde_json::{Value, json};

use super::{Item, Status, project, queue_of};
use crate::test_support::ev;

#[derive(Debug, Clone)]
enum Op {
    User(String),
    Start,
    Delta(String),
    Done(String),
    End(&'static str),
    Notice(String),
    Queue(String, bool),
    Cancel(usize),
    Promote(usize),
}

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        3 => "[a-z ]{0,6}".prop_map(Op::User),
        2 => Just(Op::Start),
        3 => "[a-z]{1,4}".prop_map(Op::Delta),
        2 => "[a-z]{1,6}".prop_map(Op::Done),
        2 => prop::sample::select(vec!["done", "stopped", "failed"]).prop_map(Op::End),
        1 => "[a-z]{1,4}".prop_map(Op::Notice),
        3 => ("[a-z]{1,4}", any::<bool>()).prop_map(|(t, n)| Op::Queue(t, n)),
        1 => (0usize..8).prop_map(Op::Cancel),
        1 => (0usize..8).prop_map(Op::Promote),
    ]
}

fn stored(seq: u64, turn: Option<i64>, kind: &str, body: &Value) -> Event {
    Event {
        seq,
        at_ms: 1000 + i64::try_from(seq).unwrap_or(0),
        data: ev(1, turn, kind, body),
    }
}

/// The events the operations write, and the seqs of the messages queued (in order).
fn events_of(ops: &[Op]) -> (Vec<Event>, Vec<u64>, Vec<u64>) {
    let (mut out, mut queued, mut gone) = (Vec::new(), Vec::new(), Vec::new());
    let (mut turn, mut open) = (0i64, false);
    for o in ops {
        let seq = out.len() as u64 + 1;
        let e = match o {
            Op::User(t) => stored(seq, None, "chat.user", &json!({ "text": t })),
            // a turn begins when none is open, and its events come until it ends
            Op::Start if open => continue,
            Op::Delta(_) | Op::Done(_) | Op::End(_) if !open => continue,
            Op::Start => {
                (turn, open) = (turn + 1, true);
                stored(
                    seq,
                    Some(turn),
                    "turn.started",
                    &json!({ "provider_id": 1, "model": "m" }),
                )
            }
            Op::Delta(t) => stored(seq, Some(turn), "text.delta", &json!({ "text": t })),
            Op::Done(t) => stored(
                seq,
                Some(turn),
                "text.done",
                &json!({ "text": t, "interrupted": false }),
            ),
            Op::End(r) => {
                open = false;
                stored(seq, Some(turn), "turn.ended", &json!({ "reason": r }))
            }
            Op::Notice(t) => stored(seq, None, "chat.notice", &json!({ "text": t })),
            Op::Queue(t, now) => {
                queued.push(seq);
                stored(
                    seq,
                    None,
                    "interject.queued",
                    &json!({ "text": t, "now": now }),
                )
            }
            Op::Cancel(i) | Op::Promote(i) => {
                let Some(target) = queued.get(i % queued.len().max(1)).copied() else {
                    continue;
                };
                gone.push(target);
                let kind = if matches!(o, Op::Cancel(_)) {
                    "interject.cancelled"
                } else {
                    "interject.promoted"
                };
                stored(seq, None, kind, &json!({ "queue_seq": target }))
            }
        };
        out.push(e);
    }
    (out, queued, gone)
}

fn users(items: &[Item]) -> Vec<(u64, String)> {
    items
        .iter()
        .filter_map(|i| match i {
            Item::User { seq, text, .. } => Some((*seq, text.clone())),
            _ => None,
        })
        .collect()
}

proptest! {
    // INV-proj-1: every message the person sent is in the chat once, in the order sent,
    // and the chat is in seq order.
    #[test]
    fn every_message_is_shown_once_in_order(ops in prop::collection::vec(op(), 0..40)) {
        let (events, _, _) = events_of(&ops);
        let items = project(&events);
        let sent: Vec<(u64, String)> = events
            .iter()
            .filter(|e| e.data.kind == "chat.user")
            .map(|e| (e.seq, serde_json::from_str::<Value>(&e.data.body).ok().and_then(|b| b["text"].as_str().map(str::to_owned)).unwrap_or_default()))
            .collect();
        prop_assert_eq!(users(&items), sent);
        prop_assert!(items.windows(2).all(|w| w[0].seq() <= w[1].seq()));
    }

    // INV-proj-2: events arriving later never change what was already settled: the messages
    // before a cut are the start of the messages after it, and a turn that ended keeps its
    // text.
    #[test]
    fn later_events_do_not_rewrite_what_was_settled(ops in prop::collection::vec(op(), 0..40), cut in 0usize..40) {
        let (events, _, _) = events_of(&ops);
        let at = cut.min(events.len());
        let (early, full) = (project(&events[..at]), project(&events));
        let (a, b) = (users(&early), users(&full));
        prop_assert_eq!(&b[..a.len()], &a[..]);
        for item in &early {
            if let Item::Bot { turn_id, status, text, .. } = item
                && *status != Status::Running
            {
                {
                    let later = full.iter().find_map(|i| match i {
                        Item::Bot { turn_id: t, text, status, .. } if t == turn_id => Some((text, status)),
                        _ => None,
                    });
                    prop_assert_eq!(later, Some((text, status)));
                }
            }
        }
    }

    // INV-turn-1: a message queued behind a running turn stays in the queue until it is
    // explicitly cancelled or sent (promoted): none is lost, and the queue is oldest first.
    #[test]
    fn a_queued_message_leaves_only_when_cancelled_or_sent(ops in prop::collection::vec(op(), 0..50)) {
        let (events, queued, gone) = events_of(&ops);
        let want: Vec<u64> = queued.iter().filter(|s| !gone.contains(s)).copied().collect();
        let got: Vec<u64> = queue_of(&events).iter().map(|q| q.seq).collect();
        prop_assert_eq!(got, want);
    }
}
