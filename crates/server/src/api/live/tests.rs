//! Tests of which picture a conversation shows.

use serde_json::{Value, json};

use super::{Pick, pick};
use crate::test_support::Client;

// FR-scr-16
#[test]
fn the_later_call_decides() {
    assert_eq!(pick(None, None), Pick::None);
    assert_eq!(pick(Some((1, 5)), None), Pick::Browser(1));
    assert_eq!(pick(None, Some((3, 5))), Pick::Screen(3));
    assert_eq!(pick(Some((1, 4)), Some((3, 5))), Pick::Screen(3));
    assert_eq!(pick(Some((2, 6)), Some((3, 5))), Pick::Browser(2));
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
    // a screenshot alone (no lock was taken) is the Bot's screen; the call stays true after the turn ended
    call(&state, 7, "computer", r#"{"action":"screenshot"}"#).await;
    let r = c.get("/api/threads/7/live").await;
    assert_eq!(r.json["current"], "screen");
    assert_eq!(r.json["screen"]["machine"]["id"], 1);
    assert_eq!(r.json["screen"]["taken"], false);
    assert_eq!(r.json["browser"], Value::Null);
    // then a page: the later call is the current one, both are there
    call(
        &state,
        7,
        "browser",
        r#"{"action":"open","machine":"host"}"#,
    )
    .await;
    let r = c.get("/api/threads/7/live").await;
    assert_eq!(r.json["current"], "browser");
    assert_eq!(r.json["browser"]["machine"]["id"], 1);
    assert_eq!(r.json["screen"]["machine"]["id"], 1);
    // another conversation has none
    assert_eq!(c.get("/api/threads/8/live").await.json["current"], "none");
    state.screen_hold().set_taken(1, true);
    let taken = c.get("/api/threads/7/live").await.json;
    assert_eq!(taken["screen"]["taken"], true);
    assert_eq!(taken["browser"]["taken"], false);
}

async fn call(state: &crate::state::AppState, thread: i64, name: &str, args: &str) {
    let body = format!(r#"{{"id":"c","name":"{name}","args":{args}}}"#);
    let mut e = anybot_store::NewEvent::new("tool.call", "bot", body);
    e.thread_id = Some(thread);
    state.db().append(e).await.unwrap();
}

#[tokio::test]
async fn the_live_answer_needs_login() {
    let mut c = Client::fresh("live_login");
    assert_eq!(
        c.get("/api/threads/7/live").await.status,
        axum::http::StatusCode::UNAUTHORIZED
    );
}
