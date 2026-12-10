//! Tests of the remote embedders against a scripted fake server.

use serde_json::Value;

use crate::embed::{EmbedApi, RemoteEmbed};
use crate::error::ErrorKind;
use crate::test_support::{Fake, Reply};

fn json(body: &str) -> Reply {
    Reply::ok("application/json", body.as_bytes())
}

fn texts(n: usize) -> Vec<String> {
    (0..n).map(|i| format!("t{i}")).collect()
}

fn sent(f: &Fake, i: usize) -> (String, Value) {
    let raw = f.requests.lock().unwrap()[i].clone();
    let (head, body) = raw.split_once("\r\n\r\n").unwrap();
    (head.to_owned(), serde_json::from_str(body).unwrap())
}

// FR-mem-10
#[tokio::test]
async fn ollama_posts_to_api_embed_and_returns_unit_vectors() {
    let f = Fake::start(vec![json(r#"{"embeddings":[[3.0,4.0],[0.0,2.0]]}"#)]).await;
    let e = RemoteEmbed::new(EmbedApi::Ollama, &format!("{}/v1/", f.base), None, "m").unwrap();
    let v = e.embed(&texts(2)).await.unwrap();
    assert_eq!(v, vec![vec![0.6, 0.8], vec![0.0, 1.0]]);
    let (head, body) = sent(&f, 0);
    assert!(head.starts_with("POST /api/embed "));
    assert_eq!(body["model"], "m");
    assert_eq!(body["input"].as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn openai_sends_the_key_and_orders_by_index() {
    let f = Fake::start(vec![json(
        r#"{"data":[{"index":1,"embedding":[0,5]},{"index":0,"embedding":[5,0]}]}"#,
    )])
    .await;
    let base = format!("{}/v1", f.base);
    let e = RemoteEmbed::new(EmbedApi::OpenAi, &base, Some("sk-test".into()), "m").unwrap();
    let v = e.embed(&texts(2)).await.unwrap();
    assert_eq!(v, vec![vec![1.0, 0.0], vec![0.0, 1.0]]);
    let (head, _) = sent(&f, 0);
    assert!(head.starts_with("POST /v1/embeddings "));
    assert!(
        head.to_lowercase()
            .contains("authorization: bearer sk-test")
    );
}

#[tokio::test]
async fn many_texts_go_in_batches() {
    let many = format!(r#"{{"embeddings":[{}]}}"#, ["[1.0]"; 32].join(","));
    let rest = format!(r#"{{"embeddings":[{}]}}"#, ["[1.0]"; 8].join(","));
    let f = Fake::start(vec![json(&many), json(&rest)]).await;
    let e = RemoteEmbed::new(EmbedApi::Ollama, &f.base, None, "m").unwrap();
    assert_eq!(e.embed(&texts(40)).await.unwrap().len(), 40);
    assert_eq!(f.hits(), 2);
}

#[tokio::test]
async fn unreachable_auth_and_missing_model_have_their_own_kinds() {
    let e = RemoteEmbed::new(EmbedApi::OpenAi, "http://127.0.0.1:1", None, "m").unwrap();
    assert_eq!(
        e.embed(&texts(1)).await.unwrap_err().kind,
        ErrorKind::Unreachable
    );
    let f = Fake::start(vec![Reply::status(401, r#"{"error":{"message":"no"}}"#)]).await;
    let e = RemoteEmbed::new(EmbedApi::OpenAi, &f.base, None, "m").unwrap();
    assert_eq!(
        e.embed(&texts(1)).await.unwrap_err().kind,
        ErrorKind::AuthInvalid
    );
    let f = Fake::start(vec![Reply::status(404, r#"{"error":"model not found"}"#)]).await;
    let e = RemoteEmbed::new(EmbedApi::Ollama, &f.base, None, "m").unwrap();
    assert_eq!(
        e.embed(&texts(1)).await.unwrap_err().kind,
        ErrorKind::Unsupported
    );
}

#[tokio::test]
async fn odd_answers_are_refused_with_a_code() {
    for body in [
        r#"{"embeddings":[[1.0,2.0],[1.0]]}"#,
        r#"{"embeddings":[[],[]]}"#,
        r#"{"embeddings":[[1.0]]}"#,
        r#"{"nothing":true}"#,
        "not json",
    ] {
        let f = Fake::start(vec![json(body)]).await;
        let e = RemoteEmbed::new(EmbedApi::Ollama, &f.base, None, "m").unwrap();
        let err = e.embed(&texts(2)).await.unwrap_err();
        assert!(
            err.message.contains("embed_bad_answer"),
            "{body}: {}",
            err.message
        );
    }
}
