//! Tests of refusing to repeat an operation whose earlier attempt never showed an end (R-D).

use std::sync::Mutex;
use std::time::Duration;

use anybot_provider::Request;
use anybot_store::Event;
use serde_json::{Value, json};

use super::unresolved_among;
use crate::test_support::ev;
use crate::test_support::lp::lp;
use crate::test_support::scripted::{Probe, Reply};

fn at(seq: u64, turn: Option<i64>, kind: &str, body: &Value) -> Event {
    Event {
        seq,
        at_ms: 0,
        data: ev(1, turn, kind, body),
    }
}

fn once(reply: Reply) -> impl Fn(&Request) -> Reply + Send + Sync + 'static {
    let slot = Mutex::new(Some(reply));
    move |_| {
        slot.lock()
            .unwrap()
            .take()
            .unwrap_or_else(|| Reply::text("好"))
    }
}

// INV-op-4
#[test]
fn only_an_earlier_unfinished_start_with_the_same_name_and_args_is_unresolved() {
    let call = at(
        1,
        Some(900),
        "tool.call",
        &json!({ "id": "a", "name": "act", "args": { "x": 1 } }),
    );
    let started = at(2, Some(900), "tool.started", &json!({ "id": "a" }));
    let args = json!({ "x": 1 });
    let calls = std::slice::from_ref(&call);
    let starts = std::slice::from_ref(&started);

    assert!(unresolved_among(calls, starts, &[], &[], 901, "act", &args));
    assert!(!unresolved_among(
        calls,
        starts,
        &[],
        &[],
        900,
        "act",
        &args
    ));
    assert!(!unresolved_among(
        calls,
        starts,
        &[],
        &[],
        901,
        "other",
        &args
    ));
    assert!(!unresolved_among(
        calls,
        starts,
        &[],
        &[],
        901,
        "act",
        &json!({ "x": 2 })
    ));
    let finished = at(3, Some(900), "tool.finished", &json!({ "id": "a" }));
    assert!(!unresolved_among(
        calls,
        starts,
        std::slice::from_ref(&finished),
        &[],
        901,
        "act",
        &args
    ));
    let reconciled = at(
        3,
        Some(900),
        "op.reconciled",
        &json!({ "id": "a", "resolution": "not_run" }),
    );
    assert!(!unresolved_among(
        calls,
        starts,
        &[],
        std::slice::from_ref(&reconciled),
        901,
        "act",
        &args
    ));
}

// INV-op-4
#[tokio::test]
async fn an_unfinished_operation_of_an_earlier_turn_is_not_sent_again() {
    let act = Probe::running("act", Duration::ZERO);
    let l = lp(
        "op-unresolved",
        vec![act.clone()],
        None,
        once(Reply::calls(&[("c2", "act", json!({ "x": 1 }))])),
    )
    .await;
    for (kind, body) in [
        (
            "tool.call",
            json!({ "id": "old", "name": "act", "args": { "x": 1 } }),
        ),
        ("tool.started", json!({ "id": "old" })),
    ] {
        l.db.append(ev(l.thread, Some(900), kind, &body))
            .await
            .unwrap();
    }
    l.say("c1", "再做一次").await;
    l.wait("turn.ended", 1).await;

    assert_eq!(act.count(), 0);
    let c2 = l
        .bodies("tool.finished")
        .await
        .into_iter()
        .find(|b| b["id"] == "c2")
        .unwrap();
    assert_eq!(c2["outcome"], "failed");
    assert_eq!(c2["text"], crate::words::UNRESOLVED_REFUSED);
}

// INV-op-4
#[tokio::test]
async fn an_earlier_operation_that_finished_does_not_block_a_repeat() {
    let act = Probe::running("act", Duration::ZERO);
    let l = lp(
        "op-resolved",
        vec![act.clone()],
        None,
        once(Reply::calls(&[("c2", "act", json!({ "x": 1 }))])),
    )
    .await;
    for (kind, body) in [
        (
            "tool.call",
            json!({ "id": "old", "name": "act", "args": { "x": 1 } }),
        ),
        ("tool.started", json!({ "id": "old" })),
        ("tool.finished", json!({ "id": "old", "outcome": "done" })),
    ] {
        l.db.append(ev(l.thread, Some(900), kind, &body))
            .await
            .unwrap();
    }
    l.say("c1", "再做一次").await;
    l.wait("turn.ended", 1).await;

    assert_eq!(act.count(), 1);
}

// INV-op-5
#[tokio::test]
async fn a_reconciled_operation_unblocks_retry() {
    let act = Probe::running("act", Duration::ZERO);
    let l = lp(
        "op-reconciled",
        vec![act.clone()],
        None,
        once(Reply::calls(&[("c2", "act", json!({ "x": 1 }))])),
    )
    .await;
    for (kind, body) in [
        (
            "tool.call",
            json!({ "id": "old", "name": "act", "args": { "x": 1 } }),
        ),
        ("tool.started", json!({ "id": "old" })),
        (
            "op.reconciled",
            json!({ "id": "old", "resolution": "not_run", "note": "checked manually" }),
        ),
    ] {
        l.db.append(ev(l.thread, Some(900), kind, &body))
            .await
            .unwrap();
    }
    l.say("c1", "確認沒跑過，重做一次").await;
    l.wait("turn.ended", 1).await;

    assert_eq!(act.count(), 1);
}

// INV-op-4
// INV-early-4
#[test]
fn a_call_started_while_it_was_written_blocks_the_calls_that_go_on_from_it() {
    let call = at(
        1,
        Some(900),
        "tool.call",
        &json!({
            "id": "a", "name": "act", "partial": true,
            "args": { "action": "batch", "steps": [{ "n": 1 }] },
        }),
    );
    let started = at(2, Some(900), "tool.started", &json!({ "id": "a" }));
    let (calls, starts) = (std::slice::from_ref(&call), std::slice::from_ref(&started));
    let again = json!({ "action": "batch", "steps": [{ "n": 1 }, { "n": 2 }] });
    let other = json!({ "action": "batch", "steps": [{ "n": 5 }, { "n": 2 }] });
    assert!(unresolved_among(
        calls,
        starts,
        &[],
        &[],
        901,
        "act",
        &again
    ));
    assert!(!unresolved_among(
        calls,
        starts,
        &[],
        &[],
        901,
        "act",
        &other
    ));
    assert!(!unresolved_among(calls, starts, &[], &[], 901, "x", &again));
    // a whole call is blocked by the same call only, not by one that goes on from it
    let whole = at(
        1,
        Some(900),
        "tool.call",
        &json!({ "id": "a", "name": "act", "args": { "action": "batch" } }),
    );
    assert!(!unresolved_among(
        std::slice::from_ref(&whole),
        starts,
        &[],
        &[],
        901,
        "act",
        &again
    ));
    // seen to its end, or settled by a person: no longer blocking
    let finished = at(3, Some(900), "tool.finished", &json!({ "id": "a" }));
    assert!(!unresolved_among(
        calls,
        starts,
        std::slice::from_ref(&finished),
        &[],
        901,
        "act",
        &again
    ));
}
