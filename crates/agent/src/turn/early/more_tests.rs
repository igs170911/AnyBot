//! Where a call started while it is written is not started: which machine it is for, and a gate that would ask.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use anybot_tools::{BoxFuture, Gate, GateCall, Verdict};

use super::tests::{FULL, HEAD, TAIL, pieces, then_answer, world, world_with};
use crate::test_support::Step;

/// A gate that would put a card up: it never says yes at once, and answers only when it is asked in full.
struct Asks(std::sync::atomic::AtomicUsize);

impl Gate for Asks {
    fn check<'a>(&'a self, _call: &'a GateCall) -> BoxFuture<'a, Verdict> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Box::pin(async { Verdict::Allow(anybot_tools::Permit::unchecked()) })
    }
    fn would_allow<'a>(&'a self, _call: &'a GateCall) -> BoxFuture<'a, bool> {
        Box::pin(async { false })
    }
}

/// The call with `machine` written in the head, as the pieces of one call and as it is in the end.
fn on_machine(machine: &str) -> (Vec<Step>, String) {
    let head = format!(r#"{{"action":"batch","machine":"{machine}","steps":[{{"n":1}},"#);
    let full =
        format!(r#"{{"action":"batch","machine":"{machine}","steps":[{{"n":1}},{{"n":2}}]}}"#);
    let mut steps = pieces(&[&head, TAIL]);
    steps.extend([Step::Call(full.clone()), Step::Done]);
    (steps, full)
}

// the steps are never done on a machine the call did not say before them
#[tokio::test]
async fn with_a_hand_paired_a_call_that_has_not_said_which_machine_is_not_started_early() {
    let w = world_with("early-hand-unsaid", None, true).await;
    let mut first = pieces(&[HEAD, TAIL]);
    first.extend([Step::Call(FULL.into()), Step::Done]);
    w.fake.script_then(1, vec![first, then_answer()]);
    w.say().await;
    w.ended().await;
    assert_eq!(w.tool.live_runs.load(Ordering::SeqCst), 0);
    assert_eq!(*w.tool.did.lock().unwrap(), [1, 2]);
}

#[tokio::test]
async fn a_call_that_says_this_machine_before_its_steps_is_started_early_even_with_a_hand() {
    let w = world_with("early-hand-host", None, true).await;
    let (steps, _) = on_machine("host");
    w.fake.script_then(1, vec![steps, then_answer()]);
    w.say().await;
    w.ended().await;
    assert_eq!(w.tool.live_runs.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn a_call_that_says_the_hand_is_never_started_early_here() {
    let w = world_with("early-hand-there", None, true).await;
    let (steps, _) = on_machine("2");
    w.fake.script_then(1, vec![steps, then_answer()]);
    w.say().await;
    w.ended().await;
    assert_eq!(w.tool.live_runs.load(Ordering::SeqCst), 0);
    assert!(w.tool.did.lock().unwrap().is_empty());
    assert_eq!(w.events("tool.finished").await[0]["text"], "ran there");
}

// the gate that would put up a card is asked after the call is written, and the stream is not held meanwhile
#[tokio::test]
async fn a_call_the_gate_would_ask_about_waits_for_the_whole_call() {
    let asks = Arc::new(Asks(std::sync::atomic::AtomicUsize::new(0)));
    let w = world("early-ask", Some(asks.clone())).await;
    let gate = Arc::new(tokio::sync::Notify::new());
    let mut first = pieces(&[HEAD]);
    first.push(Step::Gate(gate.clone()));
    first.extend(pieces(&[TAIL]));
    first.extend([Step::Call(FULL.into()), Step::Done]);
    w.fake.script_then(1, vec![first, then_answer()]);
    w.say().await;
    // the first step is written and the model goes on writing: nothing was asked, nothing began
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(asks.0.load(Ordering::SeqCst), 0);
    assert!(w.events("tool.started").await.is_empty());
    gate.notify_one();
    w.ended().await;
    assert_eq!(asks.0.load(Ordering::SeqCst), 1);
    assert_eq!(w.tool.live_runs.load(Ordering::SeqCst), 0);
    assert_eq!(*w.tool.did.lock().unwrap(), [1, 2]);
}

#[tokio::test]
async fn early_start_defers_when_plan_mode_refuses_acting_call() {
    let w = world("early-plan-refuse", None).await;
    let mut first = pieces(&[HEAD, TAIL]);
    first.extend([Step::Call(FULL.into()), Step::Done]);
    w.fake.script_then(1, vec![first, then_answer()]);
    w.agent
        .send(
            w.thread,
            "m1".into(),
            "/plan do work".into(),
            crate::SendMode::Queue,
        )
        .await
        .unwrap();
    w.ended().await;
    assert_eq!(w.tool.live_runs.load(Ordering::SeqCst), 0);
    assert!(w.tool.did.lock().unwrap().is_empty());
}
