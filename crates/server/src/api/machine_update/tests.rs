//! Tests of asking the hands to update (FR-set-27).

use anybot_machine::Caps;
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

async fn hand(state: &AppState, name: &str, version: &str, updates: bool) -> i64 {
    let caps = Caps {
        version: version.into(),
        updates,
        ..Caps::here(false, false, true)
    };
    state
        .db()
        .add_machine(
            name.into(),
            format!("k-{name}"),
            "fp".into(),
            caps.to_json(),
            version.into(),
        )
        .await
        .unwrap()
}

fn row(list: &serde_json::Value, id: i64) -> &serde_json::Value {
    list["machines"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["id"] == id)
        .unwrap()
}

// FR-set-27
#[tokio::test]
async fn the_older_hands_are_shown_and_update_with_one_ask() {
    let (mut c, state) = signed_in("hands-update").await;
    let old = hand(&state, "nas", "0.0.1", true).await;
    let legacy = hand(&state, "pi", "0.0.1", false).await;
    let same = hand(&state, "mac", env!("CARGO_PKG_VERSION"), true).await;
    let list = c.get("/api/machines").await.json;
    assert_eq!(row(&list, old)["older"], true);
    assert_eq!(row(&list, old)["can_update"], true);
    assert_eq!(row(&list, legacy)["older"], true);
    assert_eq!(row(&list, legacy)["can_update"], false);
    assert_eq!(row(&list, same)["older"], false);
    // one ask: every hand that can
    let r = c.post("/api/machines/update", json!({})).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json);
    assert_eq!(r.json["ids"], json!([old]));
    assert!(state.hub().update_wanted(old));
    let list = c.get("/api/machines").await.json;
    assert_eq!(row(&list, old)["updating"], true);
    let events = state.db().read_since(0, 1000).await.unwrap();
    assert!(events.iter().any(|e| e.data.kind == "update.hands"));
}

// FR-set-27
#[tokio::test]
async fn a_hand_that_cannot_update_itself_is_refused_with_why() {
    let (mut c, state) = signed_in("hands-cannot").await;
    let legacy = hand(&state, "pi", "0.0.1", false).await;
    let r = c
        .post("/api/machines/update", json!({"ids": [legacy]}))
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    assert_eq!(r.json["code"], "update_hand_cannot");
    let r = c.post("/api/machines/update", json!({})).await;
    assert_eq!(r.json["code"], "update_hand_none");
    assert!(!state.hub().update_wanted(legacy));
}
