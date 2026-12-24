//! Tests of the run report and the restart request.

use axum::http::StatusCode;
use serde_json::json;

use crate::state::AppState;
use crate::test_support::{Client, temp_db, vault_of};

async fn signed_in(name: &str) -> (Client, AppState) {
    let db = temp_db(name);
    let state = AppState::new(db.clone(), vault_of(&db));
    let mut c = Client::with_state(db, state.clone());
    let r = c
        .post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    (c, state)
}

// FR-set-28
#[tokio::test]
async fn the_run_report_has_the_version_uptime_and_the_real_port() {
    let (mut c, state) = signed_in("runtime-report").await;
    let r = c.get("/api/system/runtime").await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.json["version"], env!("CARGO_PKG_VERSION"));
    assert!(r.json["uptime_secs"].as_u64().is_some());
    assert_eq!(r.json["port"], json!(null));
    // the wanted port was taken: the page shows the one it got
    state.run().set_listening("0.0.0.0", 7701);
    let r = c.get("/api/system/runtime").await;
    assert_eq!(r.json["port"], 7701);
    assert_eq!(r.json["bind"], "0.0.0.0");
}

// FR-set-14
#[tokio::test]
async fn the_time_zones_are_the_host_one_and_the_list() {
    let (mut c, _state) = signed_in("runtime-zones").await;
    let r = c.get("/api/system/timezones").await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.json["host"], anybot_tools::host_zone().name());
    let names = r.json["names"].as_array().unwrap();
    assert!(names.iter().any(|n| n == "Asia/Taipei"));
    assert!(names.len() > 300);
}

// FR-set-18
#[tokio::test]
async fn restart_asks_the_run_to_start_again_and_is_logged() {
    let (mut c, state) = signed_in("runtime-restart").await;
    assert!(!state.run().restart_wanted());
    let r = c.post("/api/system/restart", json!({})).await;
    assert_eq!(r.status, StatusCode::OK);
    assert!(state.run().restart_wanted());
    let events = state.db().read_since(0, 1000).await.unwrap();
    assert!(events.iter().any(|e| e.data.kind == "system.restart"));
    // signed out: refused
    let mut stranger = c.another();
    let r = stranger.post("/api/system/restart", json!({})).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
}

// FR-set-28
#[tokio::test]
async fn the_database_check_says_it_is_sound() {
    let (mut c, _state) = signed_in("runtime-db-check").await;
    let r = c.get("/api/system/db-check").await;
    assert_eq!(r.json, json!({"running": false, "result": null}));
    let r = c.post("/api/system/db-check", json!({})).await;
    assert_eq!(r.status, StatusCode::ACCEPTED);
    assert_eq!(r.json, json!({"running": true}));
    let mut r = c.get("/api/system/db-check").await;
    for _ in 0..500 {
        if r.json["running"] == false {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        r = c.get("/api/system/db-check").await;
    }
    assert_eq!(
        r.json,
        json!({"running": false, "result": {"ok": true, "problems": []}})
    );
}

// wiki 11 「磁碟滿了」
#[tokio::test]
async fn a_full_disk_is_reported_and_new_messages_are_refused_with_a_code() {
    let (mut c, state) = signed_in("runtime-disk").await;
    let r = c.get("/api/system/disk").await;
    assert_eq!(r.json["full"], false);
    let b = c.post("/api/bots", json!({"name": "小聊"})).await.json["id"]
        .as_i64()
        .unwrap();
    let t = c.get(&format!("/api/bots/{b}/thread")).await.json["id"]
        .as_i64()
        .unwrap();
    state.db().simulate_disk_full(true);
    let _ = state
        .db()
        .append(anybot_store::NewEvent::new(
            "chat.notice",
            "bot",
            "{\"text\":\"x\"}",
        ))
        .await;
    let r = c.get("/api/system/disk").await;
    assert_eq!(r.json["full"], true);
    let r = c
        .post(
            &format!("/api/threads/{t}/messages"),
            json!({"text": "嗨", "client_id": "a"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::SERVICE_UNAVAILABLE, "{:?}", r.json);
    assert_eq!(r.json["code"], "disk_full");
    state.db().simulate_disk_full(false);
    assert!(state.db().probe_disk().await);
    let r = c.get("/api/system/disk").await;
    assert_eq!(r.json["full"], false);
}
