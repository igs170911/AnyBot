//! Tests of refusing to repeat an operation whose earlier attempt never showed an end (R-D).

use std::sync::Mutex;
use std::time::Duration;

use anybot_provider::Request;
use anybot_store::Event;
use proptest::prelude::*;
use serde_json::{Value, json};

use super::{body_of, id_of, open_calls, unresolved_among};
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

/// A conversation that called one tool `n` times, each with a result.
struct Log([Vec<Event>; 4]);

impl Log {
    fn long(n: u64) -> Self {
        let mut log = Self(Default::default());
        for i in 0..n {
            let (id, args) = (format!("c{i}"), json!({ "n": i, "text": "字".repeat(100) }));
            let call = json!({ "id": id, "name": "act", "args": args });
            log.0[0].push(at(i * 3 + 1, Some(1), "tool.call", &call));
            log.0[1].push(at(i * 3 + 2, Some(1), "tool.started", &json!({ "id": id })));
            let end = json!({ "id": id, "outcome": "done", "text": "x".repeat(300) });
            log.0[2].push(at(i * 3 + 3, Some(1), "tool.finished", &end));
        }
        log
    }

    fn check(&self, args: &Value) -> bool {
        let [calls, started, finished, reconciled] = &self.0;
        unresolved_among(calls, started, finished, reconciled, 2, "act", args)
    }

    fn timed(n: u64) -> Duration {
        let log = Self::long(n);
        let began = std::time::Instant::now();
        assert!(!log.check(&json!({ "n": -1 })));
        began.elapsed()
    }
}

/// Before every step that may change something the whole conversation is looked through: a long one must not make each
/// step wait (it took seconds when every call read the list of results again).
#[test]
fn a_long_conversation_is_looked_through_once() {
    let took = Log::timed(3000);
    assert!(took < Duration::from_secs(1), "{took:?}");
}

#[test]
#[ignore = "measurement; run by hand with --release --nocapture"]
fn perf_unresolved_among() {
    for n in [300, 1000, 3000] {
        let best = (0..5).map(|_| Log::timed(n)).min().unwrap();
        eprintln!("{n} calls: {:.2} ms", best.as_secs_f64() * 1000.0);
    }
}

/// What [`open_calls`] must find, said the plain way: for each call the lists are read from the start.
fn open_plainly([calls, started, finished, reconciled]: &[Vec<Event>; 4]) -> Vec<Value> {
    let same = |e: &Event, id: &str| id_of(e).as_deref() == Some(id);
    calls
        .iter()
        .filter(|c| c.data.turn_id != Some(2) && body_of(c)["name"] == "act")
        .filter_map(|c| {
            let id = id_of(c)?;
            let start = started.iter().find(|e| e.seq > c.seq && same(e, &id))?.seq;
            let ended = finished
                .iter()
                .chain(reconciled)
                .any(|e| e.seq > start && same(e, &id));
            (!ended).then(|| body_of(c)["args"].clone())
        })
        .collect()
}

proptest! {
    // INV-op-4: an id may come back in a later turn, a call may start twice, a result may come late or never.
    #[test]
    fn the_unfinished_calls_are_those_a_plain_reading_finds(
        log in prop::collection::vec((0usize..4, 0u8..4, 0i64..3, any::<bool>()), 0..40),
    ) {
        let kinds = ["tool.call", "tool.started", "tool.finished", "op.reconciled"];
        let mut lists: [Vec<Event>; 4] = Default::default();
        for (i, (list, id, turn, act)) in log.into_iter().enumerate() {
            let name = if act { "act" } else { "other" };
            let body = json!({ "id": format!("c{id}"), "name": name, "args": { "n": i } });
            lists[list].push(at(i as u64 + 1, Some(turn), kinds[list], &body));
        }
        let [calls, started, finished, reconciled] = &lists;
        let found: Vec<Value> = open_calls(calls, started, finished, reconciled, 2, "act")
            .into_iter()
            .map(|(args, _)| args)
            .collect();
        prop_assert_eq!(found, open_plainly(&lists));
    }
}
