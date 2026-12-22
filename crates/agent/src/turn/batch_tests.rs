//! Tests of one step's calls: side by side, in order when they share a file, a
//! command or a one-at-a-time tool, and cancelled after a refusal.

use std::sync::Arc;
use std::time::Duration;

use serde_json::json;

use super::loop_tests::Order;
use crate::test_support::lp::{L, lp};
use crate::test_support::scripted::{Probe, Reply, results_in};
use anybot_provider::{Part, Request};

/// Asks for `calls` once, then answers.
fn step_of(
    calls: Vec<(&'static str, &'static str, serde_json::Value)>,
) -> impl Fn(&Request) -> Reply + Send + Sync {
    move |r| {
        if results_in(r) == 0 {
            Reply::calls(&calls)
        } else {
            Reply::text("好")
        }
    }
}

#[tokio::test]
async fn two_waits_of_one_step_take_as_long_as_one() {
    // the first call ends only once the second one runs: one after the other, it would end before
    let second = Probe::ok("second");
    let first = Probe::after("first", &second);
    let rule = step_of(vec![("a", "first", json!({})), ("b", "second", json!({}))]);
    let l = lp("par-wait", vec![first.clone(), second.clone()], None, rule).await;
    l.say("c1", "等").await;
    l.wait("turn.ended", 1).await;
    assert_eq!((first.count(), second.count()), (1, 1));
    let order = call_order(&l).await;
    let at = |k: &str, id: &str| order.iter().position(|(a, b)| a == k && b == id).unwrap();
    assert!(
        at("tool.started", "b") < at("tool.finished", "a"),
        "{order:?}"
    );
}

/// The starts and ends of the calls as written, with the id of each call.
async fn call_order(l: &L) -> Vec<(String, String)> {
    l.events()
        .await
        .into_iter()
        .filter(|e| e.data.kind == "tool.started" || e.data.kind == "tool.finished")
        .map(|e| {
            let b: serde_json::Value = serde_json::from_str(&e.data.body).unwrap();
            (e.data.kind, b["id"].as_str().unwrap().to_owned())
        })
        .collect()
}

// FR-loop-4: Grok asked for three `type` calls in one step; run side by side, their clicks and keys went into each
// other's fields (the real desktop evaluation, 12-11)
#[tokio::test]
async fn the_calls_of_a_one_at_a_time_tool_run_in_the_order_asked() {
    // the screen's first call waits until `edit` has been called, so the last assertion does not race the clock
    let other = Probe::slow("edit", Duration::from_millis(60));
    let screen = Probe::one_at_a_time_after("computer", &other);
    let rule = step_of(vec![
        ("a", "computer", json!({ "action": "type", "id": 1 })),
        ("b", "computer", json!({ "action": "type", "id": 2 })),
        ("c", "computer", json!({ "action": "type", "id": 3 })),
        ("d", "edit", json!({ "path": "g.txt" })),
    ]);
    let l = lp("par-one", vec![screen.clone(), other.clone()], None, rule).await;
    l.say("c1", "填").await;
    l.wait("turn.ended", 1).await;
    let order = call_order(&l).await;
    let at = |k: &str, id: &str| order.iter().position(|(a, b)| a == k && b == id).unwrap();
    assert!(
        at("tool.finished", "a") < at("tool.started", "b"),
        "{order:?}"
    );
    assert!(
        at("tool.finished", "b") < at("tool.started", "c"),
        "{order:?}"
    );
    // another tool does not wait for the screen
    assert!(
        at("tool.started", "d") < at("tool.finished", "a"),
        "{order:?}"
    );
}

// FR-loop-4
#[tokio::test]
async fn calls_on_the_same_path_run_one_after_the_other() {
    let e = Probe::slow("edit", Duration::from_millis(80));
    let rule = step_of(vec![
        ("a", "edit", json!({ "path": "f.txt" })),
        ("b", "edit", json!({ "path": "f.txt" })),
        ("c", "edit", json!({ "path": "g.txt" })),
    ]);
    let l = lp("par-path", vec![e.clone()], None, rule).await;
    l.say("c1", "改").await;
    l.wait("turn.ended", 1).await;
    let order: Vec<(String, String)> = l
        .events()
        .await
        .into_iter()
        .filter(|e| e.data.kind == "tool.started" || e.data.kind == "tool.finished")
        .map(|e| {
            let b: serde_json::Value = serde_json::from_str(&e.data.body).unwrap();
            (e.data.kind, b["id"].as_str().unwrap().to_owned())
        })
        .collect();
    let at = |k: &str, id: &str| order.iter().position(|(a, b)| a == k && b == id).unwrap();
    assert!(at("tool.finished", "a") < at("tool.started", "b"));
    // another file does not wait
    assert!(at("tool.started", "c") < at("tool.finished", "a"));
}

// FR-loop-4
#[tokio::test]
async fn after_a_refusal_the_later_calls_are_cancelled_with_a_result_each() {
    let (ok, bad) = (Probe::ok("ok"), Probe::ok("bad"));
    let gate = Arc::new(Order(Default::default()));
    let rule = step_of(vec![
        ("x1", "ok", json!({})),
        ("x2", "bad", json!({})),
        ("x3", "ok", json!({})),
        ("x4", "ok", json!({})),
    ]);
    let l = lp(
        "par-deny",
        vec![ok.clone(), bad.clone()],
        Some(gate.clone()),
        rule,
    )
    .await;
    l.say("c1", "做").await;
    l.wait("turn.ended", 1).await;
    assert_eq!(ok.count(), 1);
    assert_eq!(bad.count(), 0);
    // the gate was not asked about the cancelled ones
    assert_eq!(*gate.0.lock().unwrap(), ["x1", "x2"]);
    let f = l.bodies("tool.finished").await;
    let of = |id: &str| f.iter().find(|b| b["id"] == id).unwrap().clone();
    assert_eq!(of("x2")["outcome"], "denied");
    for id in ["x3", "x4"] {
        assert_eq!(of(id)["cancelled"], true);
        assert!(of(id)["text"].as_str().unwrap().contains("取消"));
    }
    let last = l.gw.steps()[1].messages.last().unwrap().clone();
    let ids: Vec<&str> = last
        .content
        .iter()
        .filter_map(|p| match p {
            Part::ToolResult { id, .. } => Some(id.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(ids, ["x1", "x2", "x3", "x4"]);
    assert_eq!(l.ended().await["reason"], "done");
}

// FR-loop-4
// INV-tool-2
#[tokio::test]
async fn a_shell_after_a_write_in_one_step_waits_for_the_write() {
    let e = Probe::slow("edit_file", Duration::from_millis(120));
    let s = Probe::running("shell", Duration::from_millis(120));
    let rule = step_of(vec![
        ("a", "edit_file", json!({ "path": "f.txt" })),
        ("b", "shell", json!({ "command": "cat f.txt" })),
    ]);
    let l = lp("par-write-then-shell", vec![e, s], None, rule).await;
    l.say("c1", "改再看").await;
    l.wait("turn.ended", 1).await;
    let order = order_of(&l).await;
    assert!(
        at(&order, "tool.finished", "a") < at(&order, "tool.started", "b"),
        "{order:?}"
    );
}

// FR-loop-4
// INV-tool-2
#[tokio::test]
async fn a_write_after_a_shell_in_one_step_waits_for_the_shell() {
    let e = Probe::slow("edit_file", Duration::from_millis(120));
    let s = Probe::running("shell", Duration::from_millis(120));
    let rule = step_of(vec![
        ("a", "shell", json!({ "command": "ls" })),
        ("b", "edit_file", json!({ "path": "f.txt" })),
    ]);
    let l = lp("par-shell-then-write", vec![e, s], None, rule).await;
    l.say("c1", "看再改").await;
    l.wait("turn.ended", 1).await;
    let order = order_of(&l).await;
    assert!(
        at(&order, "tool.finished", "a") < at(&order, "tool.started", "b"),
        "{order:?}"
    );
}

// FR-loop-4
// INV-tool-2
#[tokio::test]
async fn the_same_file_spelled_two_ways_runs_one_after_the_other() {
    let e = Probe::slow("edit_file", Duration::from_millis(120));
    let rule = step_of(vec![
        ("a", "edit_file", json!({ "path": "./f.txt" })),
        ("b", "edit_file", json!({ "path": "f.txt" })),
    ]);
    let l = lp("par-alias", vec![e], None, rule).await;
    l.say("c1", "改").await;
    l.wait("turn.ended", 1).await;
    let order = order_of(&l).await;
    assert!(
        at(&order, "tool.finished", "a") < at(&order, "tool.started", "b"),
        "{order:?}"
    );
}

// FR-loop-4
#[tokio::test]
async fn a_read_of_another_file_runs_beside_a_write() {
    let e = Probe::slow("edit_file", Duration::from_millis(120));
    let r = Probe::slow("read_file", Duration::from_millis(120));
    let rule = step_of(vec![
        ("a", "edit_file", json!({ "path": "g.txt" })),
        ("b", "read_file", json!({ "path": "f.txt" })),
    ]);
    let l = lp("par-read-beside", vec![e, r], None, rule).await;
    l.say("c1", "改讀").await;
    l.wait("turn.ended", 1).await;
    let order = order_of(&l).await;
    assert!(
        at(&order, "tool.started", "b") < at(&order, "tool.finished", "a"),
        "{order:?}"
    );
}

async fn order_of(l: &L) -> Vec<(String, String)> {
    l.events()
        .await
        .into_iter()
        .filter(|e| e.data.kind == "tool.started" || e.data.kind == "tool.finished")
        .map(|e| {
            let b: serde_json::Value = serde_json::from_str(&e.data.body).unwrap();
            (e.data.kind, b["id"].as_str().unwrap().to_owned())
        })
        .collect()
}

fn at(order: &[(String, String)], kind: &str, id: &str) -> usize {
    order
        .iter()
        .position(|(k, i)| k == kind && i == id)
        .unwrap()
}
