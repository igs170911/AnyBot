//! Workflows on the real model husky (run by `make check-all`).

use anybot_provider::husky::Husky;
use axum::http::{Method, StatusCode};
use serde_json::json;

use super::super::flows::tests::login;
use super::tests::{bot, flow, settled};
use crate::test_support::Client;

/// The husky service, and a Bot named `name` on it.
pub(crate) async fn husky_bot(c: &mut Client, provider: Option<i64>, name: &str) -> (i64, i64) {
    let provider = match provider {
        Some(p) => p,
        None => {
            let h = Husky::load().unwrap_or_else(|e| unreachable!("{e}"));
            let body =
                json!({ "name": "husky", "protocol": "openai", "base_url": h.url, "key": h.key });
            let r = c.post("/api/providers", body).await;
            assert_eq!(r.status, StatusCode::OK);
            r.json["id"].as_i64().unwrap()
        }
    };
    let b = bot(c, name).await;
    let models = json!({ "main": { "provider_id": provider, "model": Husky::MODEL } });
    let r = c
        .send(
            Method::PUT,
            &format!("/api/bots/{b}/models"),
            Some(models),
            &[],
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json);
    (provider, b)
}

// FR-wf-12, FR-wf-5
#[tokio::test]
#[ignore = "real husky; run by make check-all"]
async fn real_flow_two_bots_in_parallel_then_a_third_joins_them() {
    let mut c = login("real_flow_parallel").await;
    let (p, a) = husky_bot(&mut c, None, "研究助理").await;
    let (_, b) = husky_bot(&mut c, Some(p), "客服助理").await;
    let (_, w) = husky_bot(&mut c, Some(p), "寫作夥伴").await;
    let g = json!({ "nodes": [
        { "id": 1, "type": "trigger" },
        { "id": 2, "type": "prompt", "text": "Topic: cats" },
        { "id": 3, "type": "bot", "bot": a, "task": "Write one short sentence about the topic. Start it with APPLE." },
        { "id": 4, "type": "bot", "bot": b, "task": "Write one short sentence about the topic. Start it with BANANA." },
        { "id": 5, "type": "bot", "bot": w, "task": "Join the two sentences below into one short paragraph." }],
      "edges": [{ "from": 1, "to": 2 }, { "from": 2, "to": 3 }, { "from": 2, "to": 4 },
                { "from": 3, "to": 5 }, { "from": 4, "to": 5 }] });
    let id = flow(&mut c, g).await;
    c.post(&format!("/api/flows/{id}/run"), json!({})).await;
    let r = settled(&mut c, id, 240).await;
    assert_eq!(r["state"], "done", "{r}");
    let s = &r["steps"];
    let (s3, s4) = (&s[2], &s[3]);
    let started_late = s3["started_ms"].as_i64().max(s4["started_ms"].as_i64());
    let ended_early = s3["ended_ms"].as_i64().min(s4["ended_ms"].as_i64());
    assert!(
        started_late < ended_early,
        "both branches worked at the same time: {r}"
    );
    let thread = s[4]["thread_id"].as_i64().unwrap();
    let page = c
        .get(&format!("/api/threads/{thread}/messages"))
        .await
        .json
        .to_string();
    let (o3, o4) = (
        s3["output"].as_str().unwrap(),
        s4["output"].as_str().unwrap(),
    );
    let first = |t: &str| t.chars().take(20).collect::<String>();
    assert!(
        page.contains(&first(o3)) && page.contains(&first(o4)),
        "the join got both results: {page}"
    );
    assert!(!s[4]["output"].as_str().unwrap().trim().is_empty());
}

// FR-wf-6, FR-wf-7
#[tokio::test]
#[ignore = "real husky; run by make check-all"]
async fn real_flow_model_card_and_a_condition_judged_by_a_model() {
    let mut c = login("real_flow_model").await;
    let (p, b) = husky_bot(&mut c, None, "小幫手").await;
    let g = json!({ "nodes": [
        { "id": 1, "type": "trigger" },
        { "id": 2, "type": "model", "provider_id": p, "model": Husky::MODEL, "prompt": "Reply with exactly one word: pong" },
        { "id": 3, "type": "check", "judge": { "by": "model", "provider_id": p, "model": Husky::MODEL },
          "condition": "the text contains the word pong" },
        { "id": 4, "type": "output", "bot": b, "text": "{結果}" }],
      "edges": [{ "from": 1, "to": 2 }, { "from": 2, "to": 3 }, { "from": 3, "to": 4, "port": "yes" }] });
    let id = flow(&mut c, g).await;
    c.post(&format!("/api/flows/{id}/run"), json!({})).await;
    let r = settled(&mut c, id, 120).await;
    assert_eq!(r["state"], "done", "{r}");
    assert!(
        r["steps"][1]["output"]
            .as_str()
            .unwrap()
            .to_lowercase()
            .contains("pong"),
        "{r}"
    );
    assert_eq!(r["steps"][2]["port"], "yes", "{r}");
}

// FR-sch-4, FR-sch-5: a schedule's time comes and a real model answers in
// its own 〔排程〕 conversation
#[tokio::test]
#[ignore = "real husky; run by make check-all"]
async fn real_schedule_time_comes_and_a_bot_answers() {
    use super::super::flow_schedule::tests::{scheduled, time_comes, with_state};
    let (mut c, state) = with_state("real_flow_schedule").await;
    let (_, b) = husky_bot(&mut c, None, "研究助理").await;
    let id = flow(&mut c, scheduled(b, "Reply with exactly one word: PONG")).await;
    time_comes(&state, id).await;
    let r = settled(&mut c, id, 240).await;
    assert_eq!(
        (r["by"].as_str(), r["state"].as_str()),
        (Some("schedule"), Some("done")),
        "{r}"
    );
    let out = r["steps"][1]["output"].as_str().unwrap_or_default();
    assert!(out.to_uppercase().contains("PONG"), "{r}");
    let job = state
        .db()
        .job(anybot_flows::JOB_KIND, id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(job.fails, 0);
}
