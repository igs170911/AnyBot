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

fn source<'a>(r: &'a Value, id: &str) -> &'a Value {
    r["sources"]
        .as_array()
        .and_then(|l| l.iter().find(|s| s["id"] == id))
        .unwrap_or(&Value::Null)
}

// FR-scr-14
#[tokio::test]
async fn the_sources_say_which_picture_can_be_looked_at_and_why_not() {
    use anybot_screen::test_support::FakeScreen;
    use anybot_screen::{NotReady, Status};
    use std::sync::Arc;
    let db = crate::test_support::temp_db("live_sources");
    let fake = FakeScreen::demo();
    let state = crate::state::AppState::new(db.clone(), crate::test_support::vault_of(&db))
        .with_screen_backend(Arc::new(fake.clone()));
    let mut c = Client::with_state(db, state.clone());
    c.post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    // a hand that is not connected: listed, with the reason
    let hand = state
        .db()
        .add_machine(
            "studio".into(),
            "k".into(),
            "f".into(),
            "{}".into(),
            "1".into(),
        )
        .await
        .unwrap();
    // the host (it has a screen) and the browser that was never opened
    let r = c.get("/api/threads/7/live").await.json;
    assert_eq!(source(&r, "browser")["ok"], false);
    assert_eq!(source(&r, "browser")["reason"], "no_browser");
    assert_eq!(source(&r, "screen:1")["ok"], true);
    assert_eq!(source(&r, "screen:1")["machine"]["is_host"], true);
    // a hand not on the Bot's list is not listed
    assert!(source(&r, &format!("screen:{hand}")).is_null());
    // the screen tool is not ready: its own code comes along
    fake.set_status(Status::NotReady(NotReady::new("permission")));
    let r = c.get("/api/threads/7/live").await.json;
    assert_eq!(source(&r, "screen:1")["ok"], false);
    assert_eq!(source(&r, "screen:1")["reason"], "permission");
    // no desktop at all: a machine with no screen
    fake.set_status(Status::NotReady(NotReady::new("no_desktop")));
    let r = c.get("/api/threads/7/live").await.json;
    assert_eq!(source(&r, "screen:1")["reason"], "no_screen");
    // once the Bot opened a page the browser can be looked at
    call(&state, 7, "browser", r#"{"action":"open"}"#).await;
    let r = c.get("/api/threads/7/live").await.json;
    assert_eq!(source(&r, "browser")["ok"], true);
}

// FR-scr-14
#[tokio::test]
async fn a_hand_that_is_not_connected_is_offline() {
    let (mut c, state) = login("live_offline").await;
    let hand = state
        .db()
        .add_machine(
            "studio".into(),
            "k".into(),
            "f".into(),
            "{}".into(),
            "1".into(),
        )
        .await
        .unwrap();
    // the Bot used the screen of that hand once: it stays in the list
    call(
        &state,
        7,
        "computer",
        &format!(r#"{{"action":"screenshot","machine":"{hand}"}}"#),
    )
    .await;
    let r = c.get("/api/threads/7/live").await.json;
    let s = source(&r, &format!("screen:{hand}"));
    assert_eq!(s["ok"], false);
    assert_eq!(s["reason"], "offline");
    assert_eq!(s["machine"]["name"], "studio");
}
