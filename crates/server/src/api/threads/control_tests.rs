//! Tests of the card answers, resume, and the length bar.

use axum::http::StatusCode;
use serde_json::json;

use crate::test_support::Client;

async fn thread(name: &str) -> (Client, i64) {
    let mut c = Client::fresh(name);
    let r = c
        .post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    let b = c.post("/api/bots", json!({"name": "小聊"})).await.json["id"]
        .as_i64()
        .unwrap();
    let t = c.get(&format!("/api/bots/{b}/thread")).await.json["id"]
        .as_i64()
        .unwrap();
    (c, t)
}

#[tokio::test]
async fn cards_need_a_waiting_turn_and_a_known_answer() {
    let (mut c, t) = thread("control_decide").await;
    let url = format!("/api/threads/{t}/decide");
    let r = c.post(&url, json!({"decision": "continue"})).await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    let r = c.post(&url, json!({"decision": "dance"})).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    let r = c
        .post(&url, json!({"decision": "teach", "text": "  "}))
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    let r = c
        .post("/api/threads/999/decide", json!({"decision": "stop"}))
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    // the Bot's question: an answer is needed, and a question to answer
    let r = c
        .post(&url, json!({"decision": "answer", "text": " "}))
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    let r = c
        .post(&url, json!({"decision": "answer", "text": "測試機"}))
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
}

#[tokio::test]
async fn resume_and_summarize_refuse_when_there_is_nothing_to_do() {
    let (mut c, t) = thread("control_resume").await;
    let r = c.post(&format!("/api/threads/{t}/resume"), json!({})).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    let r = c
        .post(&format!("/api/threads/{t}/summarize"), json!({}))
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn the_length_bar_reports_percent_and_limits() {
    let (mut c, t) = thread("control_context").await;
    let r = c.get(&format!("/api/threads/{t}/context")).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.json["window"], 128_000);
    // an empty conversation: only the system prompt and the tool list, which
    // every Bot reads every turn (about 6,400 tokens after the M5-5 trim; do
    // not raise this, make the words shorter)
    assert!(r.json["percent"].as_u64().unwrap() <= 5, "{}", r.json);
    // the same, as one measured number that may only go down
    let budget: serde_json::Value =
        serde_json::from_str(include_str!("../../../../../scripts/prompt-budget.json")).unwrap();
    let (tokens, limit) = (
        r.json["tokens"].as_u64().unwrap(),
        budget["server_fixed_tokens"].as_u64().unwrap(),
    );
    println!("fixed prompt of a new Bot with every tool: {tokens} tokens (budget {limit})");
    assert!(
        tokens <= limit,
        "the fixed prompt is {tokens} tokens, over the budget of {limit} in scripts/prompt-budget.json: \
         shorten the prompt text instead; the budget only goes down"
    );
    assert_eq!(r.json["start_pct"], 50);
    assert_eq!(r.json["summarized"], false);
}

#[tokio::test]
async fn a_steps_prompt_is_read_back_with_secrets_hidden() {
    let (mut c, t) = thread("control_prompt").await;
    let secret = c
        .post(
            "/api/secrets",
            json!({"kind": "command_key", "name": "gh", "env_name": "GH_TOKEN", "hint": "", "bots": [], "value": "ghp_canary_value_12345"}),
        )
        .await;
    assert_eq!(secret.status, StatusCode::CREATED);
    let add = |kind: &str, step: i64, body: serde_json::Value| {
        let mut e = anybot_store::NewEvent::new(kind, "bot", body.to_string());
        e.thread_id = Some(t);
        e.turn_id = Some(1);
        e.step = Some(step);
        e
    };
    let msg =
        json!({"role": "user", "parts": [{"type": "text", "text": "use ghp_canary_value_12345"}]});
    c.db.append(add("step.prompt", 1, json!({"messages": [msg]})))
        .await
        .unwrap();
    let call =
        c.db.append(add("tool.call", 1, json!({"id": "a"})))
            .await
            .unwrap();
    let r = c
        .get(&format!("/api/threads/{t}/steps/{call}/prompt"))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.json["messages"][0]["role"], "user");
    assert!(r.text.contains("use "));
    assert!(!r.text.contains("canary"));
    let none = c.get(&format!("/api/threads/{t}/steps/9999/prompt")).await;
    assert_eq!(none.status, StatusCode::NOT_FOUND);
}

// a page sends the start of a long tool result; opening the step reads it whole
#[tokio::test]
async fn a_long_step_result_comes_cut_in_the_page_and_whole_when_opened() {
    let (mut c, t) = thread("control_result").await;
    let add = |kind: &str, body: serde_json::Value| {
        let mut e = anybot_store::NewEvent::new(kind, "bot", body.to_string());
        e.thread_id = Some(t);
        e.turn_id = Some(1);
        e.step = Some(1);
        e
    };
    let long = "字".repeat(1000);
    for (kind, body) in [
        ("turn.started", json!({})),
        ("tool.call", json!({"id": "a", "name": "read", "args": {}})),
        (
            "tool.finished",
            json!({"id": "a", "outcome": "done", "text": long}),
        ),
        ("tool.call", json!({"id": "b", "name": "read", "args": {}})),
        (
            "tool.finished",
            json!({"id": "b", "outcome": "done", "text": "short"}),
        ),
    ] {
        c.db.append(add(kind, body)).await.unwrap();
    }
    let page = c.get(&format!("/api/threads/{t}/messages")).await;
    let steps = &page.json["items"][0]["steps"];
    let cut = steps[0]["result"].as_str().unwrap();
    assert!(
        cut.len() <= 600 && "字".repeat(1000).starts_with(cut),
        "{cut}"
    );
    assert_eq!(steps[0]["cut"], true);
    assert_eq!(steps[1]["result"], "short");
    assert!(steps[1].get("cut").is_none());

    let seq = steps[0]["seq"].as_u64().unwrap();
    let whole = c.get(&format!("/api/threads/{t}/steps/{seq}/result")).await;
    assert_eq!(whole.status, StatusCode::OK);
    assert_eq!(whole.json["result"], long);
    let none = c.get(&format!("/api/threads/{t}/steps/9999/result")).await;
    assert_eq!(none.status, StatusCode::NOT_FOUND);
}
