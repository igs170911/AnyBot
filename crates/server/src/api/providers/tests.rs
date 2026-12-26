//! Tests of the model-service API and the try-it stream.

mod agent;
mod commands;
mod husky;
mod keys;
mod usage;

use axum::Router;
use axum::http::{Method, StatusCode, header};
use axum::routing::{get, post};
use serde_json::{Value, json};

use crate::test_support::Client;

const ANSWER: &str = concat!(
    "data: {\"choices\":[{\"delta\":{\"content\":\"你好\"}}]}\n\n",
    "data: {\"choices\":[{\"delta\":{\"content\":\"嗎\"},\"finish_reason\":\"stop\"}]}\n\n",
    "data: {\"choices\":[],\"usage\":{\"prompt_tokens\":3,\"completion_tokens\":2}}\n\n",
    "data: [DONE]\n\n",
);

/// A fake OpenAI-compatible service on a free port; returns its base URL.
async fn fake_service() -> String {
    let app = Router::new()
        .route(
            "/v1/models",
            get(|| async { axum::Json(json!({"data": [{"id": "m2"}, {"id": "m1"}]})) }),
        )
        .route(
            "/v1/chat/completions",
            post(|| async { ([(header::CONTENT_TYPE, "text/event-stream")], ANSWER) }),
        );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}/v1", listener.local_addr().unwrap());
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    base
}

async fn login(name: &str) -> Client {
    let mut c = Client::fresh(name);
    let r = c
        .post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    c
}

pub(super) async fn put(c: &mut Client, id: i64, b: Value) -> crate::test_support::Reply {
    let path = format!("/api/providers/{id}");
    c.send(Method::PUT, &path, Some(b), &[]).await
}

fn body(name: &str, url: &str) -> Value {
    json!({"name": name, "protocol": "openai", "base_url": url})
}

#[tokio::test]
async fn providers_need_login() {
    let mut c = Client::fresh("providers_login");
    assert_eq!(
        c.get("/api/providers").await.status,
        StatusCode::UNAUTHORIZED
    );
}

// FR-prov-1, FR-prov-3
#[tokio::test]
async fn provider_crud() {
    let mut c = login("provider_crud").await;
    assert_eq!(c.get("/api/providers").await.json["providers"], json!([]));

    let r = c
        .post("/api/providers", body("本機", "http://localhost:11434/v1/"))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.json["base_url"], "http://localhost:11434/v1");
    assert_eq!(r.json["locality"], "local");
    assert_eq!(r.json["model_count"], 0);
    assert_eq!(r.json["last_test_ok"], Value::Null);
    let id = r.json["id"].as_i64().unwrap();
    let lan = c
        .post("/api/providers", body("NAS", "http://192.168.1.9:11434/v1"))
        .await;
    assert_eq!(lan.json["locality"], "lan");
    let cloud = c
        .post(
            "/api/providers",
            body("OpenAI", "https://api.openai.com/v1"),
        )
        .await;
    assert_eq!(cloud.json["locality"], "cloud");
    assert_eq!(
        c.get("/api/providers").await.json["providers"]
            .as_array()
            .unwrap()
            .len(),
        3
    );

    let r = put(&mut c, id, body("新名字", "http://localhost:1234/v1")).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.json["name"], "新名字");
    assert_eq!(
        put(&mut c, 999, body("x", "http://a.b")).await.status,
        StatusCode::NOT_FOUND
    );

    let del = c
        .send(Method::DELETE, &format!("/api/providers/{id}"), None, &[])
        .await;
    assert_eq!(del.status, StatusCode::OK);
    let again = c
        .send(Method::DELETE, &format!("/api/providers/{id}"), None, &[])
        .await;
    assert_eq!(again.status, StatusCode::NOT_FOUND);
    assert_eq!(
        c.get("/api/providers").await.json["providers"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    // 復原 brings the deleted service back; a second restore finds nothing
    let back = c
        .send(
            Method::POST,
            &format!("/api/providers/{id}/restore"),
            None,
            &[],
        )
        .await;
    assert_eq!(back.status, StatusCode::OK);
    assert_eq!(back.json["name"], "新名字");
    let twice = c
        .send(
            Method::POST,
            &format!("/api/providers/{id}/restore"),
            None,
            &[],
        )
        .await;
    assert_eq!(twice.status, StatusCode::NOT_FOUND);
}

// FR-prov-2, FR-prov-11
#[tokio::test]
async fn provider_input_is_checked() {
    let mut c = login("provider_input").await;
    for bad in [
        body("", "http://a.b/v1"),
        body("x", "not a url"),
        body("x", "http://<host>:11434/v1"),
        json!({"name": "x", "protocol": "foo", "base_url": "http://a.b"}),
    ] {
        assert_eq!(
            c.post("/api/providers", bad).await.status,
            StatusCode::BAD_REQUEST
        );
    }
    let r = c.get("/api/providers/templates").await;
    let names: Vec<&str> = r.json["templates"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "OpenAI",
            "Claude",
            "xAI",
            "Gemini",
            "OpenRouter",
            "Ollama",
            "Custom"
        ]
    );
}

// FR-prov-4, NFR-prov-6
#[tokio::test]
async fn test_stores_models() {
    let mut c = login("provider_test").await;
    let base = fake_service().await;
    let r = c.post("/api/providers", body("fake", &base)).await;
    let id = r.json["id"].as_i64().unwrap();

    let r = c
        .post(&format!("/api/providers/{id}/test"), json!({}))
        .await;
    assert_eq!(r.json, json!({"ok": true, "models": ["m1", "m2"]}));
    let list = c.get("/api/providers").await.json;
    assert_eq!(list["providers"][0]["models"], json!(["m1", "m2"]));
    assert_eq!(list["providers"][0]["last_test_ok"], true);

    // an unsaved address can be tried without storing anything
    let r = c
        .post("/api/providers/test", json!({"base_url": base}))
        .await;
    assert_eq!(r.json["ok"], true);

    // a dead address: typed error, red dot, models kept
    let dead = {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        format!("http://{}/v1", l.local_addr().unwrap())
    };
    let r = c
        .send(
            Method::PUT,
            &format!("/api/providers/{id}"),
            Some(body("fake", &dead)),
            &[],
        )
        .await;
    assert_eq!(
        r.json["model_count"], 0,
        "a new address forgets the old models"
    );
    let r = c
        .post(&format!("/api/providers/{id}/test"), json!({}))
        .await;
    assert_eq!(r.json["ok"], false);
    assert_eq!(r.json["error"]["kind"], "unreachable");
    assert_eq!(
        anybot_core::flat(r.json["error"]["message"].as_str().unwrap()),
        "kind_unreachable"
    );
    let list = c.get("/api/providers").await.json;
    assert_eq!(list["providers"][0]["last_test_ok"], false);
    assert_eq!(
        anybot_core::flat(list["providers"][0]["test_message"].as_str().unwrap()),
        "kind_unreachable"
    );
}

/// A fake service that refuses every call with a 400 that names a reason and
/// echoes a key-like word.
async fn refusing_service() -> String {
    let said = json!({"error": {"message": "bad request: sk-secret1234567890 not allowed"}});
    let app = Router::new()
        .route("/v1/models", get(|| async { StatusCode::BAD_GATEWAY }))
        .route(
            "/v1/chat/completions",
            post(move || {
                let said = said.clone();
                async move { (StatusCode::BAD_REQUEST, axum::Json(said)) }
            }),
        );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}/v1", listener.local_addr().unwrap());
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    base
}

#[tokio::test]
async fn a_refused_call_is_logged_with_the_reason_and_no_key() {
    let mut c = login("provider_refused").await;
    let base = refusing_service().await;
    let id = c.post("/api/providers", body("refuse", &base)).await.json["id"]
        .as_i64()
        .unwrap();
    c.post(
        &format!("/api/providers/{id}/try"),
        json!({"model": "m1", "text": "hi"}),
    )
    .await;
    let logged = c.db.read_since(0, 100).await.unwrap();
    let call = logged.iter().find(|e| e.data.kind == "model.call").unwrap();
    let b: Value = serde_json::from_str(&call.data.body).unwrap();
    let said = b["error_message"].as_str().unwrap();
    assert!(
        anybot_core::flat(said).contains("kind_http(kind=kind_other, status=400)")
            && said.contains("bad request"),
        "{said}"
    );
    assert!(!call.data.body.contains("sk-secret"), "{}", call.data.body);
}

#[tokio::test]
async fn try_streams_events_and_logs_the_call() {
    let mut c = login("provider_try").await;
    let base = fake_service().await;
    let id = c.post("/api/providers", body("fake", &base)).await.json["id"]
        .as_i64()
        .unwrap();
    let r = c
        .post(
            &format!("/api/providers/{id}/try"),
            json!({"model": "m1", "text": "秘密問題"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK);
    let events: Vec<Value> = r
        .text
        .lines()
        .filter_map(|l| l.strip_prefix("data:"))
        .map(|d| serde_json::from_str(d.trim()).unwrap())
        .collect();
    let kinds: Vec<&str> = events.iter().map(|e| e["type"].as_str().unwrap()).collect();
    assert_eq!(kinds, ["text_delta", "text_delta", "usage", "done"]);
    assert_eq!(events[0]["text"], "你好");

    let logged = c.db.read_since(0, 100).await.unwrap();
    let call = logged.iter().find(|e| e.data.kind == "model.call").unwrap();
    let b: Value = serde_json::from_str(&call.data.body).unwrap();
    assert_eq!(
        (b["provider_id"].as_i64(), b["model"].as_str()),
        (Some(id), Some("m1"))
    );
    assert_eq!(
        (b["input"].as_u64(), b["output"].as_u64()),
        (Some(3), Some(2))
    );
    assert_eq!(b["error_kind"], Value::Null);
    assert!(b["duration_ms"].is_u64());
    assert!(
        !call.data.body.contains("秘密"),
        "no prompt text in the log"
    );
}

#[tokio::test]
async fn try_reports_errors_as_events() {
    let mut c = login("provider_try_err").await;
    let dead = {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        format!("http://{}/v1", l.local_addr().unwrap())
    };
    let id = c.post("/api/providers", body("dead", &dead)).await.json["id"]
        .as_i64()
        .unwrap();
    let r = c
        .post(
            &format!("/api/providers/{id}/try"),
            json!({"model": "m", "text": "hi"}),
        )
        .await;
    assert!(r.text.contains("\"kind\":\"unreachable\""), "{}", r.text);
    let logged = c.db.read_since(0, 100).await.unwrap();
    let call = logged.iter().find(|e| e.data.kind == "model.call").unwrap();
    assert!(call.data.body.contains("\"error_kind\":\"unreachable\""));
}

// FR-prov-1, FR-prov-6
#[tokio::test]
async fn agent_service_is_added_without_address_or_key() {
    let mut c = login("agent_add").await;
    let r = c
        .post(
            "/api/providers",
            json!({"mode": "agent", "agent_kind": "claude", "name": ""}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json);
    assert_eq!(r.json["name"], "Claude Code");
    assert_eq!(r.json["mode"], "agent");
    assert_eq!(r.json["locality"], "cloud");
    assert_eq!(r.json["login"], "claude auth login");
    assert_eq!(r.json["launch"], Value::Null);
    assert!(r.json["command"].as_str().unwrap().starts_with("npx -y "));
    let id = r.json["id"].as_i64().unwrap();
    // an edited command is kept; the default command is not stored
    let r = put(
        &mut c,
        id,
        json!({"mode": "agent", "agent_kind": "claude", "launch": " my-agent --acp "}),
    )
    .await;
    assert_eq!(r.json["launch"], "my-agent --acp", "{}", r.text);
    assert_eq!(r.json["command"], "my-agent --acp");
    let r = put(
        &mut c,
        id,
        json!({"mode": "agent", "agent_kind": "claude", "launch": "gemini --acp"}),
    )
    .await;
    assert_eq!(r.json["launch"], "gemini --acp");
}

#[tokio::test]
async fn agent_service_rejects_bad_input() {
    let mut c = login("agent_bad").await;
    for b in [
        json!({"mode": "agent", "agent_kind": "nope"}),
        json!({"mode": "agent"}),
        json!({"mode": "agent", "agent_kind": "codex", "key": "sk-x"}),
    ] {
        assert_eq!(
            c.post("/api/providers", b).await.status,
            StatusCode::BAD_REQUEST
        );
    }
    let api = c.post("/api/providers", body("a", "http://h/v1")).await;
    let id = api.json["id"].as_i64().unwrap();
    let r = put(&mut c, id, json!({"mode": "agent", "agent_kind": "claude"})).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
}

// FR-prov-14
#[tokio::test]
async fn templates_list_the_six_agents() {
    let mut c = login("agent_templates").await;
    let r = c.get("/api/providers/templates").await;
    let kinds: Vec<&str> = r.json["agents"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["kind"].as_str().unwrap())
        .collect();
    assert_eq!(
        kinds,
        ["claude", "codex", "gemini", "cursor", "opencode", "grok"]
    );
    assert_eq!(r.json["agents"][0]["downloads"], true);
    assert_eq!(r.json["agents"][2]["login"], "gemini");
    assert!(r.json["agents"][0]["installed"].is_boolean());
    assert_eq!(r.json["agents"][3]["program"], "cursor-agent");
}
