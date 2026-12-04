//! Tests of taking the screen of a machine.

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use std::sync::Arc;

use anybot_screen::Act;
use anybot_screen::test_support::FakeScreen;

use crate::state::AppState;
use crate::test_support::{Client, temp_db, vault_of};

async fn login(name: &str) -> (Client, AppState) {
    let db = temp_db(name);
    let state = AppState::new(db.clone(), vault_of(&db));
    let mut c = Client::with_state(db, state.clone());
    let r = c
        .post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    (c, state)
}

async fn put(c: &mut Client, id: i64, taken: bool) -> (StatusCode, Value) {
    let path = format!("/api/machines/{id}/screen/taken");
    let r = c
        .send(Method::PUT, &path, Some(json!({ "taken": taken })), &[])
        .await;
    (r.status, r.json)
}

// FR-scr-15
#[tokio::test]
async fn taking_and_giving_back_the_screen_is_remembered_and_written_as_events() {
    let (mut c, state) = login("screen_taken").await;
    assert_eq!(
        put(&mut c, 1, true).await,
        (StatusCode::OK, json!({"taken": true}))
    );
    // saying it twice writes one event
    put(&mut c, 1, true).await;
    assert!(state.screen_hold().is_taken(1));
    assert_eq!(put(&mut c, 1, false).await.1["taken"], json!(false));
    assert!(!state.screen_hold().is_taken(1));
    let events = state.db().read_since(0, 1000).await.unwrap_or_default();
    let kinds: Vec<&str> = events
        .iter()
        .map(|e| e.data.kind.as_str())
        .filter(|k| k.starts_with("screen."))
        .collect();
    assert_eq!(kinds, ["screen.taken", "screen.given_back"]);
}

#[tokio::test]
async fn a_machine_that_is_not_there_has_no_screen_to_take() {
    let (mut c, _) = login("screen_taken_none").await;
    assert_eq!(put(&mut c, 99, true).await.0, StatusCode::NOT_FOUND);
}

async fn login_with_screen(name: &str) -> (Client, AppState, FakeScreen) {
    let db = temp_db(name);
    let fake = FakeScreen::demo();
    let state =
        AppState::new(db.clone(), vault_of(&db)).with_screen_backend(Arc::new(fake.clone()));
    let mut c = Client::with_state(db, state.clone());
    let r = c
        .post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    (c, state, fake)
}

async fn send(c: &mut Client, body: Value) -> (StatusCode, Value) {
    let r = c
        .send(
            Method::POST,
            "/api/machines/1/screen/input",
            Some(body),
            &[],
        )
        .await;
    (r.status, r.json)
}

// FR-scr-15
#[tokio::test]
async fn input_needs_taken_and_lands_in_screen_pixels() {
    let (mut c, _state, fake) = login_with_screen("screen_input").await;
    // the picture the page shows is half the size of the screen: (40, 110) there is (80, 220) here
    let click = json!({"type": "click", "x": 40, "y": 110, "w": 640, "h": 360});
    let (status, body) = send(&mut c, click.clone()).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert_eq!(body["code"], "screen_not_taken");
    assert!(fake.acts().is_empty());
    put(&mut c, 1, true).await;
    assert_eq!(send(&mut c, click).await.0, StatusCode::OK);
    let acts = fake.acts();
    assert!(
        matches!(acts.as_slice(), [Act::Click { at: (80, 220), .. }]),
        "{acts:?}"
    );
    // what the page cannot say is refused
    let (status, _) = send(&mut c, json!({"type": "dance"})).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

// FR-scr-15
#[tokio::test]
async fn the_input_is_written_as_a_record_without_the_text_typed() {
    let (mut c, state, _fake) = login_with_screen("screen_input_record").await;
    put(&mut c, 1, true).await;
    assert_eq!(
        send(&mut c, json!({"type": "text", "text": "hunter2"}))
            .await
            .0,
        StatusCode::OK
    );
    let events = state.db().read_since(0, 1000).await.unwrap_or_default();
    let inputs: Vec<&str> = events
        .iter()
        .filter(|e| e.data.kind == "screen.input")
        .map(|e| e.data.body.as_str())
        .collect();
    assert_eq!(inputs.len(), 1);
    assert!(inputs[0].contains("text") && !inputs[0].contains("hunter2"));
}

// FR-scr-16
#[tokio::test]
async fn a_conversation_that_has_the_screen_is_told_which_one() {
    let (mut c, state, _fake) = login_with_screen("screen_of_thread").await;
    let r = c.get("/api/threads/7/screen").await;
    assert_eq!(r.json["machine"], Value::Null);
    assert_eq!(state.screen_hold().claim(1, 3, 7), Ok(()));
    let r = c.get("/api/threads/7/screen").await;
    assert_eq!(r.json["machine"]["id"], 1);
    assert_eq!(r.json["taken"], false);
    // another conversation has none
    assert_eq!(
        c.get("/api/threads/8/screen").await.json["machine"],
        Value::Null
    );
    state.screen_hold().set_taken(1, true);
    assert_eq!(c.get("/api/threads/7/screen").await.json["taken"], true);
}
