//! FR-gate-16 in the loop: a refusal holds for the rest of the turn, until the
//! user says anything, an interjection too; then the same action is asked again.

use std::collections::{HashSet, VecDeque};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::json;

use crate::SendMode;
use crate::test_support::lp::lp;
use crate::test_support::scripted::{Probe, Reply, all_text, results_in};
use anybot_provider::Role;
use anybot_tools::{BoxFuture, Gate, GateCall, Permit, Verdict};

/// Like the real gate's memory: the user answers cards from `answers`; a
/// refused call is refused again without a card until the user speaks.
#[derive(Default)]
struct Memory {
    refused: Mutex<HashSet<(i64, String)>>,
    answers: Mutex<VecDeque<bool>>,
    cards: AtomicUsize,
    remembered: AtomicUsize,
}

impl Gate for Memory {
    fn check<'a>(&'a self, call: &'a GateCall) -> BoxFuture<'a, Verdict> {
        Box::pin(async move {
            if call.tool != "act" {
                return Verdict::Allow(Permit::unchecked());
            }
            let key = (call.thread_id, format!("{}|{}", call.tool, call.args));
            if self.refused.lock().unwrap().contains(&key) {
                self.remembered.fetch_add(1, Ordering::SeqCst);
                return Verdict::Deny("refused before".into());
            }
            self.cards.fetch_add(1, Ordering::SeqCst);
            if self.answers.lock().unwrap().pop_front() == Some(true) {
                return Verdict::Allow(Permit::unchecked());
            }
            self.refused.lock().unwrap().insert(key);
            Verdict::Deny("the user refused this".into())
        })
    }

    fn user_spoke(&self, thread_id: i64) {
        self.refused
            .lock()
            .unwrap()
            .retain(|(t, _)| *t != thread_id);
    }
}

// FR-gate-16
#[tokio::test]
async fn after_an_interjection_a_refused_action_is_asked_again() {
    let gate = Arc::new(Memory::default());
    gate.answers.lock().unwrap().extend([false, true]);
    let act = Probe::ok("act");
    let pause = Probe::slow("pause", Duration::from_millis(800));
    let rule = |r: &anybot_provider::Request| {
        let said = all_text(r, Role::User).contains("可以了");
        match results_in(r) {
            0 => Reply::calls(&[("c1", "act", json!({ "a": 1 }))]),
            1 => Reply::calls(&[("c2", "act", json!({ "a": 1 }))]),
            2 => Reply::calls(&[("c3", "pause", json!({}))]),
            3 if said => Reply::calls(&[("c4", "act", json!({ "a": 1 }))]),
            _ => Reply::text("好"),
        }
    };
    let tools: Vec<Arc<dyn anybot_tools::Tool>> = vec![act.clone(), pause];
    let l = lp("loop-refusal", tools, Some(gate.clone()), rule).await;
    l.say("m1", "做").await;
    // refused at the card, then refused again from memory, with no new card
    for _ in 0..300 {
        if gate.remembered.load(Ordering::SeqCst) == 1 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(gate.cards.load(Ordering::SeqCst), 1);
    assert_eq!(gate.remembered.load(Ordering::SeqCst), 1);
    l.agent
        .send(l.thread, "m2".into(), "可以了".into(), SendMode::Now)
        .await
        .unwrap();
    l.wait("turn.ended", 1).await;
    assert_eq!(
        gate.cards.load(Ordering::SeqCst),
        2,
        "asked again after 「可以了」"
    );
    assert_eq!(act.count(), 1, "the second card was allowed");
    assert_eq!(l.gw.steps().len(), 5);
}
