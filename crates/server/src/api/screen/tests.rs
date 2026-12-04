//! Tests of taking the screen of a machine.

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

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
