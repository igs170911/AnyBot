//! Tests that service keys are stored sealed, sent only to their own service,
//! and never shown.

use std::sync::{Arc, Mutex};

use axum::Router;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, Uri, header};
use axum::routing::{get, post};
use serde_json::{Value, json};

use crate::test_support::Client;

const CANARY: &str = "sk-ant-canary-7f3a9c1e5b";

const ANSWER: &str = concat!(
    "event: message_start\n",
    "data: {\"type\":\"message_start\",\"message\":{\"usage\":{\"input_tokens\":3,\"output_tokens\":1}}}\n\n",
    "event: content_block_delta\n",
    "data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"text_delta\",\"text\":\"你好\"}}\n\n",
    "event: message_delta\n",
    "data: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"end_turn\"},\"usage\":{\"output_tokens\":2}}\n\n",
    "event: message_stop\n",
    "data: {\"type\":\"message_stop\"}\n\n",
);

/// Requests a fake service saw: the path and the `x-api-key` header.
type Seen = Arc<Mutex<Vec<(String, Option<String>)>>>;

/// A fake Anthropic service that wants a key: without one it answers 401.
async fn fake_anthropic() -> (String, Seen) {
    async fn handle(State(seen): State<Seen>, uri: Uri, h: HeaderMap) -> axum::response::Response {
        use axum::response::IntoResponse;
        let key = h
            .get("x-api-key")
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned);
        let ok = key.is_some();
        if let Ok(mut s) = seen.lock() {
            s.push((uri.path().to_owned(), key));
        }
        if !ok {
            let body = r#"{"type":"error","error":{"type":"authentication_error","message":"x-api-key header is required"}}"#;
            return (
                StatusCode::UNAUTHORIZED,
                [(header::CONTENT_TYPE, "application/json")],
                body,
            )
                .into_response();
        }
        if uri.path() == "/v1/models" {
            return axum::Json(json!({"data": [{"id": "claude-b"}, {"id": "claude-a"}]}))
                .into_response();
        }
        ([(header::CONTENT_TYPE, "text/event-stream")], ANSWER).into_response()
    }
    let seen = Seen::default();
    let app = Router::new()
        .route("/v1/models", get(handle))
        .route("/v1/messages", post(handle))
        .with_state(seen.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    (base, seen)
}

async fn login(name: &str) -> Client {
    let mut c = Client::fresh(name);
    let r = c
        .post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    c
}

fn claude(name: &str, base: &str, key: Option<&str>) -> Value {
    let mut b = json!({"name": name, "protocol": "anthropic", "base_url": base});
    if let Some(k) = key {
        b["key"] = json!(k);
    }
    b
}

/// The database files on disk hold no plaintext key.
fn assert_disk_clean(c: &Client) {
    let dir = c.db.path().parent().unwrap().to_owned();
    let mut disk = Vec::new();
    for f in std::fs::read_dir(&dir).unwrap().flatten() {
        if f.file_name().to_string_lossy().starts_with("anybot.db") {
            disk.extend(std::fs::read(f.path()).unwrap());
        }
    }
    assert!(!disk.windows(CANARY.len()).any(|w| w == CANARY.as_bytes()));
}

/// A debug print of a client holding the key.
fn debug_print(base: &str) -> String {
    let t = anybot_provider::Timeouts::default();
    let backoff = anybot_provider::Backoff::instant();
    let svc = anybot_provider::Service::new("anthropic", base, Some(CANARY.into()), t, backoff);
    format!("{svc:?}")
}

// NFR-prov-3
#[tokio::test]
async fn key_never_leaks() {
    let mut c = login("key_never_leaks").await;
    let (base, seen) = fake_anthropic().await;
    // Everything the outside world could read, collected as text.
    let mut out: Vec<String> = Vec::new();

    let r = c
        .post("/api/providers", claude("Claude", &base, Some(CANARY)))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.json["has_key"], true);
    assert!(r.json.get("key").is_none());
    out.push(r.text);
    let id = r.json["id"].as_i64().unwrap();

    // a key typed into the dialog can be tried before saving
    let r = c
        .post(
            "/api/providers/test",
            json!({"base_url": base, "protocol": "anthropic", "key": CANARY}),
        )
        .await;
    assert_eq!(r.json["ok"], true);
    out.push(r.text);

    let r = c
        .post(&format!("/api/providers/{id}/test"), json!({}))
        .await;
    assert_eq!(
        r.json,
        json!({"ok": true, "models": ["claude-a", "claude-b"]})
    );
    out.push(r.text);

    let r = c
        .post(
            &format!("/api/providers/{id}/try"),
            json!({"model": "claude-a", "text": "嗨"}),
        )
        .await;
    assert!(r.text.contains("你好"), "{}", r.text);
    out.push(r.text);

    // an edit without a key keeps the stored one
    let r = crate::api::providers::tests::put(&mut c, id, claude("改名", &base, None)).await;
    assert_eq!(r.json["has_key"], true);
    out.push(r.text);
    out.push(c.get("/api/providers").await.text);

    // errors: a service without a key is refused and says so without any key
    let r = c
        .post("/api/providers", claude("無鑰匙", &base, None))
        .await;
    let other = r.json["id"].as_i64().unwrap();
    let r = c
        .post(&format!("/api/providers/{other}/test"), json!({}))
        .await;
    assert_eq!(r.json["error"]["kind"], "auth_invalid");
    out.push(r.text);
    let r = c
        .post(
            &format!("/api/providers/{other}/try"),
            json!({"model": "m", "text": "hi"}),
        )
        .await;
    out.push(r.text);

    // the event log
    for e in c.db.read_since(0, 1000).await.unwrap() {
        out.push(format!("{:?}", e));
    }
    out.push(debug_print(&base));
    assert_disk_clean(&c);

    for text in &out {
        assert!(!text.contains(CANARY), "key leaked in: {text}");
    }
    // while the key really was used for the service that owns it
    let keys: Vec<Option<String>> = seen
        .lock()
        .unwrap()
        .iter()
        .map(|(_, k)| k.clone())
        .collect();
    assert!(keys.contains(&Some(CANARY.to_owned())));
}

// NFR-prov-3
#[tokio::test]
async fn key_is_sent_only_to_its_url() {
    let mut c = login("key_only_to_url").await;
    let (with_key, seen_a) = fake_anthropic().await;
    let (without, seen_b) = fake_anthropic().await;
    let a = c
        .post("/api/providers", claude("有", &with_key, Some(CANARY)))
        .await
        .json["id"]
        .as_i64()
        .unwrap();
    let b = c
        .post("/api/providers", claude("無", &without, None))
        .await
        .json["id"]
        .as_i64()
        .unwrap();
    for id in [a, b] {
        c.post(&format!("/api/providers/{id}/test"), json!({}))
            .await;
        c.post(
            &format!("/api/providers/{id}/try"),
            json!({"model": "m", "text": "hi"}),
        )
        .await;
    }
    let a_keys: Vec<_> = seen_a
        .lock()
        .unwrap()
        .iter()
        .map(|(_, k)| k.clone())
        .collect();
    let b_keys: Vec<_> = seen_b
        .lock()
        .unwrap()
        .iter()
        .map(|(_, k)| k.clone())
        .collect();
    assert!(!a_keys.is_empty() && a_keys.iter().all(|k| k.as_deref() == Some(CANARY)));
    assert!(!b_keys.is_empty() && b_keys.iter().all(Option::is_none));
    // an explicit clear removes the key
    let r = crate::api::providers::tests::put(
        &mut c,
        a,
        json!({"name": "有", "protocol": "anthropic", "base_url": with_key, "clear_key": true}),
    )
    .await;
    assert_eq!(r.json["has_key"], false);
}

// FR-prov-1, NFR-prov-3
#[tokio::test]
async fn api_never_returns_plaintext() {
    let mut c = login("api_no_plaintext").await;
    let r = c
        .post(
            "/api/providers",
            claude("Claude", "http://127.0.0.1:9", Some(CANARY)),
        )
        .await;
    assert_eq!(r.json["has_key"], true);
    let list = c.get("/api/providers").await;
    assert!(!list.text.contains(CANARY));
    assert_eq!(list.json["providers"][0]["has_key"], true);
    assert!(list.json["providers"][0].get("key").is_none());
    assert!(
        !c.get("/api/providers/templates")
            .await
            .text
            .contains(CANARY)
    );
}
