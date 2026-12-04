//! Tests of which picture a conversation shows.

use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::{Pick, pick};
use crate::test_support::Client;

// FR-scr-16
#[test]
fn the_tool_used_last_is_the_one_shown() {
    let now = Instant::now();
    let earlier = now.checked_sub(Duration::from_secs(5)).unwrap_or(now);
    assert_eq!(pick(None, None), Pick::None);
    assert_eq!(pick(Some((1, now)), None), Pick::Browser(1));
    assert_eq!(pick(None, Some((3, now))), Pick::Screen(3));
    assert_eq!(pick(Some((1, earlier)), Some((3, now))), Pick::Screen(3));
    assert_eq!(pick(Some((2, now)), Some((3, earlier))), Pick::Browser(2));
    assert_eq!(pick(Some((2, now)), Some((3, now))), Pick::Browser(2));
}

async fn login(name: &str) -> (Client, crate::state::AppState) {
    use crate::test_support::{temp_db, vault_of};
    let db = temp_db(name);
    let state = crate::state::AppState::new(db.clone(), vault_of(&db));
    let mut c = Client::with_state(db, state.clone());
    let r = c
        .post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    assert_eq!(r.status, axum::http::StatusCode::OK);
    (c, state)
}

// FR-scr-16
#[tokio::test]
async fn a_conversation_is_told_which_picture_it_has() {
    let (mut c, state) = login("live_of_thread").await;
    let r = c.get("/api/threads/7/live").await;
    assert_eq!(r.json["current"], "none");
    assert_eq!(r.json["browser"], Value::Null);
    assert_eq!(r.json["screen"], Value::Null);
    assert_eq!(state.screen_hold().claim(1, 3, 7), Ok(()));
    let r = c.get("/api/threads/7/live").await;
    assert_eq!(r.json["current"], "screen");
    assert_eq!(r.json["screen"]["machine"]["id"], 1);
    assert_eq!(r.json["screen"]["taken"], false);
    assert_eq!(r.json["browser"], Value::Null);
    // another conversation has none
    assert_eq!(c.get("/api/threads/8/live").await.json["current"], "none");
    state.screen_hold().set_taken(1, true);
    let taken = c.get("/api/threads/7/live").await.json;
    assert_eq!(taken["screen"]["taken"], true);
}

#[tokio::test]
async fn the_live_answer_needs_login() {
    let mut c = Client::fresh("live_login");
    assert_eq!(
        c.get("/api/threads/7/live").await.status,
        axum::http::StatusCode::UNAUTHORIZED
    );
}
