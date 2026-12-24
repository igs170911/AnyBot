//! Asked for something that is not there, or with a field that is not what it must be: every page of the server refuses
//! with its own code, never with "something broke", and nothing is kept.

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use crate::AppState;
use crate::test_support::hand::{caps, paired};
use crate::test_support::{Client, temp_db, vault_of};

async fn login(name: &str) -> Client {
    let mut c = Client::fresh(name);
    c.post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    c
}

async fn refused(c: &mut Client, method: Method, path: &str, body: Value, code: &str) {
    let r = c.send(method, path, Some(body), &[]).await;
    assert!(
        r.status.is_client_error(),
        "{path}: {} {}",
        r.status,
        r.text
    );
    assert_eq!(r.json["code"], code, "{path}: {}", r.text);
}

// FR-skill-3
#[tokio::test]
async fn a_skill_that_is_not_there_cannot_be_compared_deleted_brought_back_or_trusted() {
    let mut c = login("refuse-skills").await;
    for (method, tail) in [
        (Method::GET, "diff?from=1&to=2"),
        (Method::DELETE, ""),
        (Method::POST, "undelete"),
        (Method::POST, "trust"),
        (Method::GET, "allowed-tools"),
        (Method::POST, "allowed-tools/rules"),
    ] {
        let path = format!("/api/skills/999/{tail}");
        let path = path.trim_end_matches('/');
        refused(&mut c, method, path, json!({}), "not_found_skill").await;
    }
    let gone = "/api/skills/pending/999";
    refused(
        &mut c,
        Method::DELETE,
        gone,
        json!({}),
        "not_found_pending_skill",
    )
    .await;
}

#[tokio::test]
async fn an_mcp_server_with_a_field_of_another_kind_is_not_kept() {
    let mut c = login("refuse-mcp").await;
    let good = json!({ "name": "a", "transport": "stdio", "command": "true" });
    for (field, value, code) in [
        ("command", json!(5), "mcp_bad_config"),
        ("transport", json!("pigeon"), "mcp_bad_config"),
        ("args", json!("-v"), "mcp_bad_config"),
        ("args", json!([1]), "mcp_bad_config"),
        ("env", json!(["A=b"]), "mcp_bad_config"),
        ("env", json!({ "A": 5 }), "mcp_bad_config"),
        ("env", json!({ "A": { "secret": "x" } }), "mcp_bad_config"),
        ("env", json!({ "": "x" }), "mcp_bad_config"),
        ("enabled", json!("yes"), "mcp_bad_config"),
        ("bots", json!("all"), "bad_members"),
        ("bots", json!(["one"]), "bad_members"),
    ] {
        let mut body = good.clone();
        body[field] = value;
        refused(&mut c, Method::POST, "/api/mcp", body, code).await;
    }
    assert_eq!(c.get("/api/mcp").await.json["servers"], json!([]));
}

// FR-prov-2
#[tokio::test]
async fn a_service_with_a_bad_field_is_not_saved_and_a_new_key_is_only_told_to_be_there() {
    let mut c = login("refuse-providers").await;
    let long = "x".repeat(61);
    let agent = |name: &str| json!({ "mode": "agent", "agent_kind": "claude", "name": name });
    let api = |name: &str, key: &str| json!({ "name": name, "base_url": "http://127.0.0.1:1/v1", "key": key });
    refused(
        &mut c,
        Method::POST,
        "/api/providers",
        agent(&long),
        "name_length",
    )
    .await;
    refused(
        &mut c,
        Method::POST,
        "/api/providers",
        api(&long, ""),
        "name_length",
    )
    .await;
    let r = c.send(Method::PUT, "/api/providers/999", Some(api("a", "")), &[]);
    assert_eq!(r.await.status, StatusCode::NOT_FOUND);

    let made = c.post("/api/providers", api("a", "")).await.json;
    assert_eq!(made["has_key"], false);
    let path = format!("/api/providers/{}", made["id"]);
    let mut set = async |key: &str| c.send(Method::PUT, &path, Some(api("a", key)), &[]).await;
    let kept = set("sk-test-not-a-key").await;
    assert_eq!(kept.json["has_key"], true, "{}", kept.text);
    assert!(!kept.text.contains("sk-test-not-a-key"));
    // left out, the key stays
    assert_eq!(set("").await.json["has_key"], true);
}

// FR-mem-4
#[tokio::test]
async fn a_note_that_is_not_there_or_belongs_to_nobody_is_refused() {
    let mut c = login("refuse-notes").await;
    refused(
        &mut c,
        Method::PUT,
        "/api/memory/999",
        json!({}),
        "not_found_note",
    )
    .await;
    let gone = "/api/memory/999/delete";
    refused(&mut c, Method::POST, gone, json!({}), "not_found_note").await;
    let note = json!({ "title": "Tea", "body": "Oolong", "kind": "topic" });
    let made = c.post("/api/memory", note.clone()).await;
    assert!(made.status.is_success(), "{}", made.text);
    let path = format!("/api/memory/{}", made.json["id"]);
    refused(
        &mut c,
        Method::PUT,
        &path,
        json!({ "scope": "bot" }),
        "note_scope",
    )
    .await;
    refused(
        &mut c,
        Method::PUT,
        &path,
        json!({ "kind": "poem" }),
        "bad_kind",
    )
    .await;
    let read = c.get(&path).await;
    assert!(read.text.contains("Oolong"), "{}", read.text);
    // deleted, and its name used again: it cannot come back over the new one
    let r = c.post(&format!("{path}/delete"), json!({})).await;
    assert!(r.status.is_success(), "{}", r.text);
    let again = c.post("/api/memory", note).await;
    assert!(again.status.is_success(), "{}", again.text);
    let back = format!("{path}/restore");
    refused(&mut c, Method::POST, &back, json!({}), "note_taken").await;
}

// What is asked of something that is gone, or was never there, says which thing it was
#[tokio::test]
async fn a_message_no_longer_waiting_a_change_unknown_and_a_device_without_push_are_told_apart() {
    let mut c = login("refuse-rest").await;
    let bot = c.post("/api/bots", json!({ "name": "A" })).await.json["id"].clone();
    let t = c.post(&format!("/api/bots/{bot}/threads"), json!({})).await;
    let queue = format!("/api/threads/{}/queue/999", t.json["id"]);
    let cancel = format!("{queue}/cancel");
    refused(&mut c, Method::POST, &cancel, json!({}), "queued_gone").await;
    let now = format!("{queue}/now");
    refused(&mut c, Method::POST, &now, json!({}), "queued_gone").await;
    let revert = "/api/history/999999/revert";
    refused(&mut c, Method::POST, revert, json!({}), "not_found_change").await;
    let kinds = json!({ "done": true, "ask": true, "approve": false });
    refused(&mut c, Method::PUT, "/api/push/kinds", kinds, "push_off").await;
    refused(
        &mut c,
        Method::POST,
        "/api/push/test",
        json!({}),
        "push_off",
    )
    .await;
    let long = format!("/api/search?q={}", "x".repeat(2000));
    refused(&mut c, Method::GET, &long, json!({}), "search_long").await;
}

// FR-scr-24
#[tokio::test]
async fn the_screen_of_a_hand_that_is_away_cannot_be_checked_again() {
    let db = temp_db("refuse-retry");
    let state = AppState::new(db.clone(), vault_of(&db));
    let mut c = Client::with_state(db, state.clone());
    c.post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    let id = paired(&state, &caps()).await;
    let r = c
        .post(&format!("/api/machines/{id}/screen/retry"), json!({}))
        .await;
    assert_eq!(r.status, StatusCode::BAD_GATEWAY, "{}", r.text);
    assert!(r.text.contains("studio"), "{}", r.text);
}

// A workflow that watches a page: looking at one that cannot be read says so before it is saved
#[tokio::test]
async fn a_page_to_watch_that_cannot_be_read_is_said_at_once() {
    let mut c = login("refuse-watch").await;
    let watch = json!({ "url": "http://127.0.0.1:1/", "words": "" });
    let r = c.post("/api/flows/watch/look", watch).await;
    assert!(r.status.is_client_error(), "{}", r.text);
    assert!(
        r.json["code"]
            .as_str()
            .unwrap_or("")
            .starts_with("flow_page_"),
        "{}",
        r.text
    );
}

// The key of a service is lost with the master key: what is asked of the model fails and says why
#[tokio::test]
async fn a_service_whose_key_cannot_be_opened_answers_with_the_reason() {
    let db = temp_db("refuse-key");
    let mut c = Client::new(db.clone());
    c.post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    let body =
        json!({ "name": "a", "base_url": "http://127.0.0.1:1/v1", "key": "sk-test-not-a-key" });
    let id = c.post("/api/providers", body).await.json["id"].clone();
    std::fs::write(db.data_dir().join("master.key"), "cd".repeat(32)).unwrap();
    let mut again = c.restarted();
    let path = format!("/api/providers/{id}/try");
    let r = again
        .post(&path, json!({ "model": "m", "text": "hi" }))
        .await;
    assert!(
        r.text.contains("error") && !r.text.contains("sk-test"),
        "{}",
        r.text
    );
}
