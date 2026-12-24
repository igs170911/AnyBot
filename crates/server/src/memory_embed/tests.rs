//! Tests of the remote embedders and the test button's endpoint against a fake embeddings server.

use std::sync::{Arc, Mutex};

use anybot_store::NewProvider;
use anybot_tools::{EmbedState, Embedder};
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::post;
use axum::{Json, Router};
use serde_json::{Value, json};

use super::*;
use crate::test_support::{Client, temp_db, vault_of};

type Seen = Arc<Mutex<Vec<(String, Option<String>, Value)>>>;

fn note(s: &Seen, path: &str, h: &HeaderMap, b: &Value) {
    let auth = h.get("authorization").and_then(|v| v.to_str().ok());
    s.lock()
        .unwrap()
        .push((path.to_owned(), auth.map(str::to_owned), b.clone()));
}

async fn ollama(State(s): State<Seen>, h: HeaderMap, Json(b): Json<Value>) -> Json<Value> {
    note(&s, "ollama", &h, &b);
    let n = b["input"].as_array().map_or(0, Vec::len);
    Json(json!({"embeddings": vec![[0.0, 3.0, 4.0]; n]}))
}

async fn openai(
    State(s): State<Seen>,
    h: HeaderMap,
    Json(b): Json<Value>,
) -> (StatusCode, Json<Value>) {
    note(&s, "openai", &h, &b);
    if h.get("authorization")
        .is_none_or(|v| v != "Bearer sk-secret")
    {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({"error": {"message": "no"}})),
        );
    }
    let n = b["input"].as_array().map_or(0, Vec::len);
    let data: Vec<Value> = (0..n)
        .map(|i| json!({"index": i, "embedding": [4.0, 3.0, 0.0]}))
        .collect();
    (StatusCode::OK, Json(json!({"data": data})))
}

/// Ollama's and OpenAI's embeddings endpoints, 3 numbers per text, noting what came.
async fn fake() -> (String, Seen) {
    let seen: Seen = Arc::default();
    let app = Router::new()
        .route("/api/embed", post(ollama))
        .route("/v1/embeddings", post(openai))
        .with_state(seen.clone());
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(l, app).await });
    (base, seen)
}

async fn provider(db: &Db, vault: &Vault, base: &str, key: Option<&str>) -> i64 {
    let p = db
        .add_provider(NewProvider::api("embeds", "openai", format!("{base}/v1")))
        .await
        .unwrap();
    if let Some(k) = key {
        vault
            .set_provider_key(db, p.id, "embeds key", k)
            .await
            .unwrap();
    }
    p.id
}

fn choice(source: &str, provider: i64, model: &str) -> Choice {
    Choice {
        source: source.into(),
        provider,
        model: model.into(),
    }
}

// FR-mem-10
#[tokio::test]
async fn ollama_model_of_a_saved_service_makes_unit_vectors() {
    let (base, seen) = fake().await;
    let db = temp_db("embed_ollama");
    let vault = vault_of(&db);
    let id = provider(&db, &vault, &base, None).await;
    let e = ServiceEmbedder::of(&db, &vault, &choice("ollama", id, "bge-m3")).unwrap();
    assert_eq!(e.model(), "ollama:bge-m3");
    assert_eq!(e.state(), EmbedState::Missing);
    let v = e.embed(vec!["a".into(), "b".into()], false).await.unwrap();
    assert_eq!(v, vec![vec![0.0, 0.6, 0.8]; 2]);
    assert_eq!(e.state(), EmbedState::Ready);
    let seen = seen.lock().unwrap();
    assert_eq!(seen[0].0, "ollama");
    assert_eq!(seen[0].2["model"], "bge-m3");
}

#[tokio::test]
async fn openai_model_sends_the_vault_key_and_a_wrong_key_is_an_auth_error() {
    let (base, seen) = fake().await;
    let db = temp_db("embed_openai");
    let vault = vault_of(&db);
    let id = provider(&db, &vault, &base, Some("sk-secret")).await;
    let e = ServiceEmbedder::of(&db, &vault, &choice("openai", id, "m")).unwrap();
    assert!(e.prepare().await.is_ok());
    assert_eq!(
        seen.lock().unwrap()[0].1.as_deref(),
        Some("Bearer sk-secret")
    );
    let bare = provider(&db, &vault, &base, None).await;
    let e = ServiceEmbedder::of(&db, &vault, &choice("openai", bare, "m")).unwrap();
    let err = e.prepare().await.unwrap_err();
    assert!(err.contains("kind_http"), "{err}");
    assert!(matches!(e.state(), EmbedState::Failed(_)));
}

#[tokio::test]
async fn a_choice_that_cannot_work_says_why() {
    let db = temp_db("embed_problem");
    let vault = vault_of(&db);
    assert_eq!(choice("builtin", 0, "").problem(&db).await, None);
    assert_eq!(
        choice("ollama", 0, "m").problem(&db).await,
        Some("embed_need_provider")
    );
    assert_eq!(
        choice("ollama", 99, "m").problem(&db).await,
        Some("embed_provider_gone")
    );
    let id = provider(&db, &vault, "http://127.0.0.1:1", None).await;
    assert_eq!(
        choice("ollama", id, " ").problem(&db).await,
        Some("embed_need_provider")
    );
    assert_eq!(choice("ollama", id, "m").problem(&db).await, None);
    let gone = ServiceEmbedder::of(&db, &vault, &choice("openai", 99, "m")).unwrap();
    assert!(
        gone.prepare()
            .await
            .unwrap_err()
            .contains("embed_provider_gone")
    );
}

#[tokio::test]
async fn the_test_button_shows_dimension_and_latency_or_the_failure() {
    let (base, _) = fake().await;
    let mut c = Client::fresh("embed_test_api");
    let r = c
        .post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    let db = c.db.clone();
    let vault = vault_of(&db);
    let id = provider(&db, &vault, &base, None).await;
    let ok = c
        .post(
            "/api/memory/embedder/test",
            json!({"source": "ollama", "provider": id, "model": "m"}),
        )
        .await;
    assert_eq!(ok.json["ok"], true, "{}", ok.json);
    assert_eq!(ok.json["dim"], 3);
    assert!(ok.json["ms"].is_u64());
    // the fake's OpenAI endpoint wants a key this service does not have
    let no = c
        .post(
            "/api/memory/embedder/test",
            json!({"source": "openai", "provider": id, "model": "m"}),
        )
        .await;
    assert_eq!(no.json["ok"], false);
    assert_eq!(no.json["kind"], "auth_invalid");
    for body in [
        json!({"source": "builtin"}),
        json!({"source": "ollama", "provider": 0, "model": "m"}),
        json!({"source": "ollama", "provider": 999, "model": "m"}),
        json!({"source": "other"}),
    ] {
        let r = c.post("/api/memory/embedder/test", body).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST);
    }
}

// FR-mem-10: switching to a service's model and back re-makes the vectors, and the choice is saved
#[tokio::test]
async fn switching_the_model_saves_the_choice_and_makes_the_vectors_again() {
    use crate::state::AppState;
    use anybot_tools::test_support::WordsEmbedder;
    let (base, _) = fake().await;
    let db = temp_db("embed_switch");
    let vault = vault_of(&db);
    let state = AppState::new(db.clone(), vault.clone())
        .with_embedder(Arc::new(WordsEmbedder::new("words")));
    let mut c = Client::with_state(db.clone(), state.clone());
    let r = c
        .post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    for (title, body) in [("王小明", "手機 0912"), ("咖啡", "早上喝手沖")] {
        c.post("/api/memory", json!({"title": title, "body": body}))
            .await;
    }
    state.meaning().sync().await.unwrap();
    let now = c.get("/api/memory/embedder").await;
    assert_eq!(now.json["source"], "builtin");
    assert_eq!(now.json["using"], "words");
    assert_eq!(now.json["vectors"], json!([{"model": "words", "count": 2}]));

    let id = provider(&db, &vault, &base, None).await;
    let put = |source: &str, provider: i64, model: &str| json!({"source": source, "provider": provider, "model": model});
    // refused: nothing is saved and the model in use stays
    let bad = c
        .send(
            axum::http::Method::PUT,
            "/api/memory/embedder",
            Some(put("ollama", 0, "m")),
            &[],
        )
        .await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST);
    assert_eq!(state.meaning().embedder().model(), "words");

    let ok = c
        .send(
            axum::http::Method::PUT,
            "/api/memory/embedder",
            Some(put("ollama", id, "bge-m3")),
            &[],
        )
        .await;
    assert_eq!(ok.status, StatusCode::OK, "{}", ok.json);
    assert_eq!(ok.json["using"], "ollama:bge-m3");
    assert_eq!(Choice::load(&db).await, choice("ollama", id, "bge-m3"));
    // the vectors of the old model are not used meanwhile
    assert!(!state.meaning().ready());
    state.meaning().sync().await.unwrap();
    let after = c.get("/api/memory/embedder").await;
    assert_eq!(
        after.json["vectors"],
        json!([{"model": "ollama:bge-m3", "count": 2}])
    );
    assert_eq!(after.json["meaning"]["state"], "ready");

    // back to the built-in model: its vectors are made again
    let back = c
        .send(
            axum::http::Method::PUT,
            "/api/memory/embedder",
            Some(put("builtin", 0, "")),
            &[],
        )
        .await;
    assert_eq!(back.json["using"], "words");
    state.meaning().sync().await.unwrap();
    let last = c.get("/api/memory/embedder").await;
    assert_eq!(
        last.json["vectors"],
        json!([{"model": "words", "count": 2}])
    );
}

// A service of another kind has no address to ask for vectors: it says so and nothing is sent
#[tokio::test]
async fn a_service_that_cannot_make_vectors_is_named_as_the_reason() {
    let db = temp_db("embed_kind");
    let vault = vault_of(&db);
    let claude = NewProvider::api("claude", "anthropic", "http://127.0.0.1:1");
    let id = db.add_provider(claude).await.unwrap().id;
    let e = ServiceEmbedder::of(&db, &vault, &choice("openai", id, "m")).unwrap();
    let why = e.run(&["a".to_owned()]).await.unwrap_err();
    assert!(
        why.message.contains("embed_provider_kind"),
        "{}",
        why.message
    );
    let shown = format!("{e:?}");
    assert!(shown.starts_with("ServiceEmbedder("), "{shown}");
    assert!(ServiceEmbedder::of(&db, &vault, &choice("builtin", 0, "")).is_none());
}
