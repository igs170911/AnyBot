//! Tests of one step's calls: side by side, cancelled after a refusal, and
//! several JSON objects in one call (#292).

use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::json;

use super::loop_tests::Order;
use crate::test_support::lp::lp;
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
    let w = Probe::slow("wait", Duration::from_millis(400));
    let rule = step_of(vec![("a", "wait", json!({})), ("b", "wait", json!({}))]);
    let l = lp("par-wait", vec![w.clone()], None, rule).await;
    let began = Instant::now();
    l.say("c1", "等").await;
    l.wait("turn.ended", 1).await;
    assert_eq!(w.count(), 2);
    assert!(
        began.elapsed() < Duration::from_millis(750),
        "{:?}",
        began.elapsed()
    );
}

// FR-loop-4: Grok asked for three `type` calls in one step; run side by side, their clicks and keys went into each
// other's fields (the real desktop evaluation, 12-11)
#[tokio::test]
async fn the_calls_of_a_one_at_a_time_tool_run_in_the_order_asked() {
    let screen = Probe::one_at_a_time("computer", Duration::from_millis(60));
    let other = Probe::slow("edit", Duration::from_millis(60));
    let rule = step_of(vec![
        ("a", "computer", json!({ "action": "type", "id": 1 })),
        ("b", "computer", json!({ "action": "type", "id": 2 })),
        ("c", "computer", json!({ "action": "type", "id": 3 })),
        ("d", "edit", json!({ "path": "g.txt" })),
    ]);
    let l = lp("par-one", vec![screen.clone(), other.clone()], None, rule).await;
    l.say("c1", "填").await;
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

#[tokio::test]
async fn a_call_with_several_json_objects_runs_one_and_says_so() {
    let p = Probe::ok("look");
    let rule = |r: &Request| {
        if results_in(r) == 0 {
            let mut reply = Reply::calls(&[]);
            reply.events.insert(
                0,
                anybot_provider::Event::ToolCall {
                    id: "x1".into(),
                    name: "look".into(),
                    args_json: r#"{"a":1}{"a":2}"#.into(),
                },
            );
            reply
        } else {
            Reply::text("好")
        }
    };
    let l = lp("par-json", vec![p.clone()], None, rule).await;
    l.say("c1", "看").await;
    l.wait("turn.ended", 1).await;
    assert_eq!(p.count(), 1);
    assert_eq!(p.args_seen.lock().unwrap()[0], json!({ "a": 1 }));
    let f = l.bodies("tool.finished").await;
    let text = f[0]["text"].as_str().unwrap();
    assert!(
        text.starts_with("結果") && text.contains("2 段 JSON"),
        "{text}"
    );
}
