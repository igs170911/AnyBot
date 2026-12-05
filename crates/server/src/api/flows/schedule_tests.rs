//! Tests of a scheduled workflow through HTTP: pause, go on, a rule that
//! never comes round, and the timer starting a run on the real agent.

use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use anybot_flows::{BoxFuture, Clock, Graph, JOB_KIND, Timer, Zone};
use axum::http::StatusCode;
use serde_json::{Value, json};

use super::super::flow_runs::tests::{bot, flow, settled};
use super::super::flows::tests::{login, put};
use crate::state::AppState;
use crate::test_support::{Client, temp_db, vault_of};

/// A clock the test sets.
pub(crate) struct SetClock(pub AtomicI64);

impl Clock for SetClock {
    fn now_ms(&self) -> i64 {
        self.0.load(Ordering::SeqCst)
    }
    fn sleep_until(&self, _ms: i64) -> BoxFuture<'_, ()> {
        Box::pin(tokio::time::sleep(std::time::Duration::from_millis(10)))
    }
    fn zone(&self) -> Zone {
        Zone::Here
    }
}

pub(crate) fn scheduled(bot: i64, task: &str) -> Value {
    json!({ "nodes": [
        { "id": 1, "type": "trigger", "on": "schedule",
          "rule": { "freq": "days", "time": "09:00" } },
        { "id": 2, "type": "bot", "bot": bot, "task": task }],
      "edges": [{ "from": 1, "to": 2 }] })
}

/// A signed-in client and the server's state, to drive the timer by hand.
pub(crate) async fn with_state(name: &str) -> (Client, AppState) {
    let db = temp_db(name);
    let state = AppState::new(db.clone(), vault_of(&db));
    let mut c = Client::with_state(db, state.clone());
    let r = c
        .post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    (c, state)
}

/// Let the timer on `state` find the time of `flow` come: the run's id.
pub(crate) async fn time_comes(state: &AppState, flow: i64) {
    let now = anybot_flows::SystemClock.now_ms();
    let clock = Arc::new(SetClock(AtomicI64::new(now)));
    let timer = Timer::new(state.flows().clone(), clock.clone());
    timer.sync().await.unwrap();
    let job = state.db().job(JOB_KIND, flow).await.unwrap().unwrap();
    clock.0.store(job.next_ms.unwrap() + 1000, Ordering::SeqCst);
    timer.tick().await.unwrap();
}

// FR-sch-9, FR-sch-3
#[tokio::test]
async fn pausing_going_on_and_a_rule_that_never_comes_round() {
    let mut c = login("flows_schedule_pause").await;
    let b = bot(&mut c, "研究助理").await;
    let id = flow(&mut c, scheduled(b, "查競品價格")).await;
    let r = c.post(&format!("/api/flows/{id}/pause"), json!({})).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json);
    assert_eq!(r.json["schedule"]["paused"], true);
    let r = c.post(&format!("/api/flows/{id}/resume"), json!({})).await;
    assert_eq!(r.json["schedule"]["paused"], false);
    let one = c.get(&format!("/api/flows/{id}")).await.json;
    assert!(one["schedule"]["next_ms"].as_i64().unwrap() > 0, "{one}");

    let manual = c.post("/api/flows", json!({ "name": "手動" })).await.json["id"].clone();
    let r = c
        .post(&format!("/api/flows/{manual}/pause"), json!({}))
        .await;
    assert_eq!(
        (r.status, r.json["code"].as_str()),
        (StatusCode::BAD_REQUEST, Some("flow_not_scheduled"))
    );
    assert!(c.get(&format!("/api/flows/{manual}")).await.json["schedule"].is_null());

    let mut past = scheduled(b, "x");
    past["nodes"][0]["rule"] = json!({ "freq": "once", "date": "2020-01-01", "time": "09:00" });
    let r = put(
        &mut c,
        &format!("/api/flows/{id}"),
        json!({ "name": "晨報", "graph": past }),
    )
    .await;
    assert_eq!(r.json["code"], "flow_rule_never");
    let mut few = scheduled(b, "x");
    few["nodes"][0]["rule"] = json!({ "freq": "minutes", "every": 2 });
    let r = c
        .post("/api/flows", json!({ "name": "太頻繁", "graph": few }))
        .await;
    assert_eq!(
        (r.json["code"].as_str(), r.json["params"]["n"].as_str()),
        (Some("flow_rule_too_often"), Some("5"))
    );
    // a once rule that already ran can still be saved unchanged (renamed)
    let g: Graph = serde_json::from_value(past).unwrap();
    assert!(super::super::flow_schedule::never(&g, Some(&g)).is_ok());
    assert!(super::super::flow_schedule::never(&g, None).is_err());
}

// FR-sch-4, FR-sch-5: the timer starts a run on the real agent, in a
// conversation titled 〔排程〕
#[tokio::test]
async fn the_timer_starts_a_run_in_a_schedule_conversation() {
    let (mut c, state) = with_state("flows_schedule_run").await;
    let b = bot(&mut c, "研究助理").await;
    let id = flow(&mut c, scheduled(b, "查競品價格")).await;
    time_comes(&state, id).await;
    let r = settled(&mut c, id, 30).await;
    assert_eq!(r["by"], "schedule", "{r}");
    let thread = r["steps"][1]["thread_id"].as_i64().unwrap();
    let t = c.get(&format!("/api/threads/{thread}")).await.json;
    let title = t["title"].as_str().unwrap_or_default().to_owned();
    assert!(
        title.starts_with("〔排程〕晨報 ") && title.contains('/'),
        "{t}"
    );
}
