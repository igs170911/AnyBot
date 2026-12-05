//! Tests of the workflow runs through HTTP, on the real agent (a Bot with
//! no model fails its turn the way it would for anyone).

use std::time::Duration;

use axum::http::StatusCode;
use serde_json::{Value, json};

use super::super::flows::tests::login;
use crate::test_support::Client;

pub(crate) async fn bot(c: &mut Client, name: &str) -> i64 {
    let r = c.post("/api/bots", json!({ "name": name })).await;
    r.json["id"].as_i64().unwrap()
}

pub(crate) async fn flow(c: &mut Client, graph: Value) -> i64 {
    let r = c
        .post("/api/flows", json!({ "name": "晨報", "graph": graph }))
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.json);
    r.json["id"].as_i64().unwrap()
}

/// The newest run once it has ended or waits (at most `secs`).
pub(crate) async fn settled(c: &mut Client, flow: i64, secs: u64) -> Value {
    for _ in 0..secs * 10 {
        let r = c.get(&format!("/api/flows/{flow}/runs")).await.json["runs"][0].clone();
        if matches!(
            r["state"].as_str(),
            Some("done" | "failed" | "stopped" | "waiting")
        ) {
            return r;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    unreachable!("the run did not settle")
}

// FR-wf-13, FR-wf-15
#[tokio::test]
async fn running_needs_steps_and_unknown_runs_are_not_found() {
    let mut c = login("flows_run_refused").await;
    let id = c.post("/api/flows", json!({ "name": "空" })).await.json["id"]
        .as_i64()
        .unwrap();
    let r = c.post(&format!("/api/flows/{id}/run"), json!({})).await;
    assert_eq!(
        (r.status, r.json["code"].as_str()),
        (StatusCode::BAD_REQUEST, Some("flow_no_steps"))
    );
    assert!(
        c.get(&format!("/api/flows/{id}/runs")).await.json["runs"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    for what in ["stop", "continue", "resume"] {
        let r = c
            .post(&format!("/api/flow-runs/777/{what}"), json!({}))
            .await;
        assert_eq!(r.json["code"], "flow_run_not_found");
    }
    assert_eq!(
        c.post("/api/flows/55/run", json!({})).await.status,
        StatusCode::NOT_FOUND
    );
}

// FR-wf-9, FR-wf-8, FR-wf-19
#[tokio::test]
async fn words_go_through_an_approval_into_a_bots_chat() {
    let mut c = login("flows_run_output").await;
    let b = bot(&mut c, "小幫手").await;
    let g = json!({ "nodes": [{ "id": 1, "type": "trigger" },
                              { "id": 2, "type": "prompt", "text": "今天三則新聞" },
                              { "id": 3, "type": "approve", "prompt": "放進聊天？" },
                              { "id": 4, "type": "output", "bot": b, "text": "{結果}" }],
                    "edges": [{ "from": 1, "to": 2 }, { "from": 2, "to": 3 }, { "from": 3, "to": 4 }] });
    let id = flow(&mut c, g).await;
    let run = c
        .post(&format!("/api/flows/{id}/run"), json!({ "input": "x" }))
        .await
        .json["run_id"]
        .as_i64()
        .unwrap();
    let r = settled(&mut c, id, 10).await;
    assert_eq!(
        (r["state"].as_str(), r["by"].as_str()),
        (Some("waiting"), Some("manual"))
    );
    let again = c.post(&format!("/api/flows/{id}/run"), json!({})).await;
    assert_eq!(
        (again.status, again.json["code"].as_str()),
        (StatusCode::CONFLICT, Some("flow_already_running"))
    );
    c.post(
        &format!("/api/flow-runs/{run}/continue"),
        json!({ "node": 3 }),
    )
    .await;
    let r = settled(&mut c, id, 10).await;
    assert_eq!(r["state"], "done", "{r}");
    assert!(r["steps"][1]["ms"].is_i64(), "how long each step took: {r}");
    let thread = c.get(&format!("/api/bots/{b}/thread")).await.json["id"]
        .as_i64()
        .unwrap();
    let page = c
        .get(&format!("/api/threads/{thread}/messages"))
        .await
        .json
        .to_string();
    assert!(page.contains("今天三則新聞"), "{page}");
}

// FR-wf-5, FR-wf-16
#[tokio::test]
async fn a_bot_card_is_a_turn_in_a_new_conversation_and_its_failure_fails_the_run() {
    let mut c = login("flows_run_bot").await;
    let b = bot(&mut c, "研究助理").await;
    let g = json!({ "nodes": [{ "id": 1, "type": "trigger" }, { "id": 2, "type": "bot", "bot": b, "task": "找新聞" }],
                    "edges": [{ "from": 1, "to": 2 }] });
    let id = flow(&mut c, g).await;
    c.post(&format!("/api/flows/{id}/run"), json!({ "input": "台北" }))
        .await;
    let r = settled(&mut c, id, 20).await;
    assert_eq!(r["state"], "failed", "a Bot with no model fails: {r}");
    assert!(
        r["why"].as_str().unwrap().contains("flow_bot_failed"),
        "{r}"
    );
    let thread = r["steps"][1]["thread_id"].as_i64().unwrap();
    let t = c.get(&format!("/api/threads/{thread}")).await.json;
    assert_eq!(t["title"], "〔工作流〕晨報 第 1 步", "{t}");
    let page = c
        .get(&format!("/api/threads/{thread}/messages"))
        .await
        .json
        .to_string();
    assert!(page.contains("找新聞") && page.contains("台北"), "{page}");
    c.send(
        axum::http::Method::DELETE,
        &format!("/api/bots/{b}"),
        None,
        &[],
    )
    .await;
    c.post(&format!("/api/flows/{id}/run"), json!({})).await;
    let r = settled(&mut c, id, 20).await;
    assert!(r["why"].as_str().unwrap().contains("flow_bot_gone"), "{r}");
    let r = c
        .post(&format!("/api/flows/{id}/nodes/1/try"), json!({}))
        .await;
    assert_eq!(r.json["code"], "flow_cannot_try");
}
