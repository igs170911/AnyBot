//! The secrets API: values go in and never come out; the recovery key flow.

use axum::http::{Method, StatusCode};
use serde_json::json;

use crate::AppState;
use crate::test_support::{Client, Reply, temp_db, vault_of};

const VALUE: &str = "ghp_canary_value_12345";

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

async fn send(c: &mut Client, m: Method, path: &str, body: serde_json::Value) -> Reply {
    c.send(m, path, Some(body), &[]).await
}

fn new_key() -> serde_json::Value {
    json!({"kind": "command_key", "name": "github", "env_name": "GITHUB_TOKEN", "hint": "gh 用", "bots": [], "value": VALUE})
}

#[tokio::test]
async fn value_is_never_returned() {
    let (mut c, _s) = login("secrets-api").await;
    let r = c.post("/api/secrets", new_key()).await;
    assert_eq!(r.status, StatusCode::CREATED);
    let id = r.json["secret"]["id"].as_i64().unwrap();
    assert!(!r.text.contains("canary"));
    let list = c.get("/api/secrets").await;
    assert_eq!(list.json["secrets"][0]["name"], "github");
    assert_eq!(list.json["locked"], serde_json::Value::Null);
    assert!(!list.text.contains("canary"));
    let patch = json!({"hint": "新的提示", "value": "another-value-999"});
    let r = send(&mut c, Method::PUT, &format!("/api/secrets/{id}"), patch).await;
    assert_eq!(r.status, StatusCode::OK);
    assert!(!r.text.contains("another"));
    // Bad input is a 400 with an explanation; same name is refused.
    assert_eq!(
        c.post("/api/secrets", new_key()).await.status,
        StatusCode::BAD_REQUEST
    );
    let bad = json!({"kind": "nope", "name": "x", "value": "v"});
    assert_eq!(
        c.post("/api/secrets", bad).await.status,
        StatusCode::BAD_REQUEST
    );
    let url = format!("/api/secrets/{id}");
    let gone = c.send(Method::DELETE, &url, None, &[]).await;
    assert_eq!(gone.status, StatusCode::NO_CONTENT);
    let again = c.send(Method::DELETE, &url, None, &[]).await;
    assert_eq!(again.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn needs_login() {
    let db = temp_db("secrets-auth");
    let mut c = Client::new(db);
    assert_eq!(c.get("/api/secrets").await.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn recovery_first_time_then_password() {
    let (mut c, _s) = login("secrets-recovery").await;
    let first = c.post("/api/secrets/recovery/show", json!({})).await;
    assert_eq!(first.status, StatusCode::OK);
    let words = first.json["words"].as_array().unwrap().clone();
    assert_eq!(words.len(), 24);
    assert_eq!(
        c.get("/api/secrets").await.json["recovery_acknowledged"],
        false
    );
    let ack = c.post("/api/secrets/recovery/acknowledge", json!({})).await;
    assert_eq!(ack.status, StatusCode::NO_CONTENT);
    // After that the words need the password again.
    let wrong = c
        .post(
            "/api/secrets/recovery/show",
            json!({"password": "nope-nope"}),
        )
        .await;
    assert_eq!(wrong.status, StatusCode::UNAUTHORIZED);
    let ok = c
        .post(
            "/api/secrets/recovery/show",
            json!({"password": "longenough"}),
        )
        .await;
    assert_eq!(ok.json["words"].as_array().unwrap(), &words);
}

#[tokio::test]
async fn restore_on_a_machine_that_lost_its_key() {
    let (mut c, s) = login("secrets-restore").await;
    c.post("/api/secrets", new_key()).await;
    let words = c.post("/api/secrets/recovery/show", json!({})).await.json["words"].clone();
    // A server on the same database but with no master key.
    let dir = s.db().path().parent().unwrap().to_path_buf();
    std::fs::remove_file(dir.join("master.key")).unwrap();
    let mut c2 = c.restarted();
    // `restarted` builds a new state over the same files, so the key is gone.
    let list = c2.get("/api/secrets").await;
    assert!(list.json["locked"].is_string(), "{}", list.text);
    let bad = c2
        .post(
            "/api/secrets/recovery/restore",
            json!({"words": "abandon abandon"}),
        )
        .await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST);
    let joined = words
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w.as_str().unwrap())
        .collect::<Vec<_>>()
        .join(" ");
    let ok = c2
        .post("/api/secrets/recovery/restore", json!({"words": joined}))
        .await;
    assert_eq!(ok.status, StatusCode::NO_CONTENT);
    assert_eq!(
        c2.get("/api/secrets").await.json["locked"],
        serde_json::Value::Null
    );
}

#[tokio::test]
async fn refusals_are_codes_with_params_not_chinese_text() {
    let (mut c, _s) = login("secrets-codes").await;
    let mut long = new_key();
    long["name"] = json!(" padded ");
    let r = c.post("/api/secrets", long).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert_eq!(r.json["code"], "secret_name_empty");
    let mut env = new_key();
    env["env_name"] = json!("1BAD");
    assert_eq!(
        c.post("/api/secrets", env).await.json["code"],
        "secret_env_bad"
    );
    assert_eq!(
        c.post("/api/secrets", new_key()).await.status,
        StatusCode::CREATED
    );
    let again = c.post("/api/secrets", new_key()).await;
    assert_eq!(again.json["code"], "secret_name_taken");
}
