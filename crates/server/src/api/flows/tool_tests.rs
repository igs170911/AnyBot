//! The workflow tool is wired into every Bot's turn and what it makes is the
//! same workflow the canvas reads (FR-wf-21, 22).

use std::time::Duration;

use anybot_tools::{Permit, ToolContext};
use serde_json::{Value, json};

use super::super::flow_runs::real_tests::husky_bot;
use super::super::flow_schedule::tests::with_state;
use crate::test_support::Client;

async fn flow_changes(c: &Client) -> Vec<(Option<i64>, Value)> {
    let evs = c.db.read_since(0, 2000).await.unwrap();
    evs.into_iter()
        .filter(|e| e.data.kind == "flow.changed")
        .map(|e| {
            (
                e.data.thread_id,
                serde_json::from_str(&e.data.body).unwrap(),
            )
        })
        .collect()
}

// FR-wf-21: a Bot's toolbox has it, and what it makes is on /api/flows
#[tokio::test]
async fn every_bot_can_call_it_and_the_canvas_reads_what_it_made() {
    let (mut c, state) = with_state("flow_tool_wired").await;
    let b = super::super::flow_runs::tests::bot(&mut c, "研究助理").await;
    let tool = state
        .agent()
        .toolbox()
        .find("workflow")
        .expect("the tool is there");
    let thread = c.get(&format!("/api/bots/{b}/thread")).await.json["id"]
        .as_i64()
        .unwrap();
    let ctx = ToolContext {
        db: state.db().clone(),
        bot_id: b,
        thread_id: thread,
        turn_id: 1,
        step: 1,
        call_id: "w1".into(),
        stop: tokio::sync::watch::channel(false).1,
        permit: Permit::unchecked(),
        sees: false,
        more: None,
    };
    let args = json!({ "action": "create", "name": "晨報", "steps": [{ "task": "找新聞" }] });
    let out = tool.run(args, ctx).await;
    assert!(!out.is_error, "{}", out.text);
    let flows = c.get("/api/flows").await.json;
    assert_eq!(flows["flows"][0]["name"], "晨報");
    assert_eq!(flows["flows"][0]["graph"]["nodes"][1]["bot"], b);
    let ch = flow_changes(&c).await;
    assert_eq!(ch[0].0, Some(thread));
}

// FR-wf-21, FR-wf-22, FR-wf-14: a real model makes a workflow in a turn
#[tokio::test]
#[ignore = "real husky; run by make check-all"]
async fn real_flow_tool_a_bot_makes_a_workflow_in_a_turn() {
    let (mut c, _state) = with_state("real_flow_tool").await;
    let (_, b) = husky_bot(&mut c, None, "研究助理").await;
    let thread = c.get(&format!("/api/bots/{b}/thread")).await.json["id"]
        .as_i64()
        .unwrap();
    let text = "Use the workflow tool now: create a workflow named Morning with one bot step whose task is \"find news\", and one sticky note that says hello near step 2. Do not ask me anything.";
    let r = c
        .post(
            &format!("/api/threads/{thread}/messages"),
            json!({ "client_id": "m1", "text": text }),
        )
        .await;
    assert!(r.status.is_success(), "{}", r.json);
    let mut flows = Value::Null;
    for _ in 0..240 {
        flows = c.get("/api/flows").await.json;
        if flows["flows"].as_array().is_some_and(|a| !a.is_empty()) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    let f = &flows["flows"][0];
    assert!(f.is_object(), "no workflow was made: {flows}");
    let nodes = f["graph"]["nodes"].as_array().unwrap();
    assert!(nodes.iter().any(|n| n["type"] == "bot"), "{f}");
    let notes = f["graph"]["notes"].as_array().unwrap();
    assert!(notes.iter().all(|n| n["author"] == "研究助理"), "{f}");
    let ch = flow_changes(&c).await;
    assert_eq!(ch[0].0, Some(thread));
    assert!(ch[0].1["touched"].as_array().is_some_and(|t| !t.is_empty()));
}
