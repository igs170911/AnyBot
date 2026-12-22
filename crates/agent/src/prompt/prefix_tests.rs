//! After a summary the conversation only grows at its end, so the prompt cache keeps what came before.

use anybot_provider::{Message, Part, Role};
use anybot_store::Event;
use proptest::prelude::*;
use serde_json::json;

use super::steps::Replay;
use super::{Files, build_messages_with};
use crate::looping::Estimator;
use crate::test_support::ev;

/// A log being written: one turn after another, with a summary somewhere.
#[derive(Default)]
struct Log(Vec<Event>);

impl Log {
    fn put(&mut self, turn: i64, kind: &str, body: &serde_json::Value) -> u64 {
        let seq = self.0.len() as u64 + 1;
        self.0.push(Event {
            seq,
            at_ms: 0,
            data: ev(1, Some(turn), kind, body),
        });
        seq
    }

    fn step(&mut self, turn: i64, tool: &str, chars: usize) {
        let id = format!("c{}", self.0.len());
        let call = json!({ "id": id, "name": tool, "args": {} });
        self.put(turn, "step.model", &json!({ "text": "", "calls": [call] }));
        let text = "字".repeat(chars);
        self.put(
            turn,
            "tool.finished",
            &json!({ "id": id, "outcome": "done", "text": text }),
        );
    }

    fn user(&mut self, turn: i64, text: &str, interjected: bool) -> u64 {
        let mut b = json!({ "text": text });
        if interjected {
            b["interjected"] = json!(true);
        }
        let seq = self.put(turn, "chat.user", &b);
        // two chunks of memory, one of them the same as two messages ago
        let pieces: Vec<serde_json::Value> = [seq % 3, 9]
            .iter()
            .map(|n| json!({ "id": format!("{n}"), "head": format!("第{seq}次"), "body": "內容" }))
            .collect();
        self.put(
            turn,
            "memory.carried",
            &json!({ "seq": seq, "pieces": pieces, "items": [] }),
        );
        seq
    }

    fn summary(&mut self, turn: i64, keep_from: u64) {
        let b = json!({ "text": "摘要", "keep_from_seq": keep_from, "recent_user": [] });
        self.put(turn, "context.summary", &b);
    }
}

fn build(events: &[Event]) -> Vec<Message> {
    build_messages_with("", events, &Files::new(), Replay::default())
}

/// Every part in order with who said it: neighbouring messages of one side are one message that grows.
fn flat(messages: &[Message]) -> Vec<(Role, Part)> {
    messages
        .iter()
        .flat_map(|m| m.content.iter().map(|p| (m.role, p.clone())))
        .collect()
}

/// Tokens of `after` that are not the unchanged beginning it shares with `before`.
fn resent(before: &[Message], after: &[Message]) -> u64 {
    let (a, b) = (flat(before), flat(after));
    let same = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    b[same..]
        .iter()
        .map(|(role, p)| {
            let m = Message {
                role: *role,
                content: vec![p.clone()],
            };
            Estimator::raw(&[m], &[])
        })
        .sum()
}

// INV-ctx-9
#[test]
fn the_turn_after_a_summary_does_not_send_the_turn_before_it_again() {
    let mut l = Log::default();
    l.user(1, "一", false);
    l.put(1, "text.done", &json!({ "text": "好" }));
    let keep = l.0.len() as u64 + 1;
    l.summary(1, keep);
    l.user(2, "做事", false);
    for _ in 0..5 {
        l.step(2, "read_file", 2000);
    }
    let before = build(&l.0);
    l.put(2, "text.done", &json!({ "text": "完成" }));
    l.user(3, "謝謝", false);
    let after = build(&l.0);
    let n = resent(&before, &after);
    assert!(
        n < 250,
        "{n} of {} tokens sent again",
        Estimator::raw(&after, &[])
    );
}

#[derive(Debug, Clone)]
struct Turn {
    tools: Vec<u8>,
    /// The person spoke up after this many steps.
    remark: Option<usize>,
}

fn turns() -> impl Strategy<Value = Vec<Turn>> {
    let one = (
        proptest::collection::vec(0u8..3, 0..4),
        proptest::option::of(0usize..4),
    )
        .prop_map(|(tools, remark)| Turn { tools, remark });
    proptest::collection::vec(one, 1..6)
}

proptest! {
    // INV-ctx-9
    #[test]
    fn once_a_summary_stands_the_messages_only_grow_at_the_end(
        turns in turns(), at in 0usize..12, back in 0u64..8,
    ) {
        let mut l = Log::default();
        // where the log stood with every call answered: what a step could have sent
        let mut cuts = Vec::new();
        let mut summary = None;
        let mut n = 0;
        for (i, t) in turns.iter().enumerate() {
            let id = i64::try_from(i).unwrap() + 1;
            l.user(id, &format!("第{i}句"), false);
            cuts.push(l.0.len());
            for (k, tool) in t.tools.iter().enumerate() {
                l.step(id, ["read", "shell", "ask_bot"][usize::from(*tool)], 5);
                if t.remark == Some(k) {
                    l.user(id, "插一句", true);
                }
                if n == at && summary.is_none() {
                    let starts: Vec<u64> = l.0.iter()
                        .filter(|e| matches!(e.data.kind.as_str(), "chat.user" | "step.model"))
                        .map(|e| e.seq)
                        .collect();
                    let keep = starts[starts.len().saturating_sub(usize::try_from(back).unwrap() + 1)];
                    l.summary(id, keep);
                    summary = Some(l.0.len());
                }
                n += 1;
                cuts.push(l.0.len());
            }
            l.put(id, "text.done", &json!({ "text": "好" }));
        }
        let Some(from) = summary else { return Ok(()) };
        let sent: Vec<Vec<(Role, Part)>> = cuts
            .iter()
            .filter(|c| **c >= from)
            .map(|c| flat(&build(&l.0[..*c])))
            .collect();
        for w in sent.windows(2) {
            prop_assert_eq!(&w[0][..], &w[1][..w[0].len()]);
        }
    }
}
