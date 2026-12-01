//! Tests of the first-run step and the Ollama scan.

use std::net::Ipv4Addr;
use std::time::{Duration, Instant};

use axum::http::StatusCode;
use serde_json::{Value, json};
use tokio::net::TcpListener;

use crate::test_support::{Client, temp_db, vault_of};
use crate::{AppState, ScanConfig as Config};

async fn step(c: &mut Client) -> Value {
    let r = c.get("/api/setup").await;
    assert_eq!(r.status, StatusCode::OK);
    r.json["step"].clone()
}

#[tokio::test]
async fn step_follows_the_data() {
    let mut c = Client::fresh("setup_step");
    assert_eq!(step(&mut c).await, json!(1));
    let r = c
        .post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(step(&mut c).await, json!(2));
    let p = json!({"name": "本機", "protocol": "openai", "base_url": "http://localhost:11434/v1"});
    assert_eq!(c.post("/api/providers", p).await.status, StatusCode::OK);
    assert_eq!(step(&mut c).await, json!(3));
    let r = c.post("/api/bots", json!({"name": "小研"})).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(step(&mut c).await, Value::Null);
}

#[tokio::test]
async fn step_needs_no_login_and_says_only_the_step() {
    let mut c = Client::fresh("setup_public");
    let r = c.get("/api/setup").await;
    assert_eq!(r.json, json!({"step": 1}));
}

#[tokio::test]
async fn scan_needs_login() {
    let mut c = Client::fresh("setup_scan_login");
    let r = c.post("/api/setup/ollama-scan", json!({})).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
}

async fn scanning_client(name: &str, port: u16) -> Client {
    let db = temp_db(name);
    let state = AppState::new(db.clone(), vault_of(&db)).with_scan(Config { port, lan: false });
    let mut c = Client::with_state(db, state);
    let r = c
        .post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    c
}

#[tokio::test]
async fn scan_finds_a_listener_on_this_machine() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let mut c = scanning_client("setup_scan_found", port).await;
    let r = c.post("/api/setup/ollama-scan", json!({})).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(
        r.json["urls"],
        json!([format!("http://127.0.0.1:{port}/v1")])
    );
}

#[tokio::test]
async fn scan_without_a_listener_is_empty_within_three_seconds() {
    let port = {
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        l.local_addr().unwrap().port()
    };
    let mut c = scanning_client("setup_scan_none", port).await;
    let started = Instant::now();
    let r = c.post("/api/setup/ollama-scan", json!({})).await;
    assert_eq!(r.json["urls"], json!([]));
    assert!(started.elapsed() < Duration::from_secs(3));
}

#[tokio::test]
async fn sweep_of_a_whole_subnet_is_bounded() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let targets = super::scan::neighbours(Ipv4Addr::new(127, 0, 0, 7));
    assert_eq!(targets.len(), 254);
    let started = Instant::now();
    let found = super::scan::sweep(targets, port).await;
    assert_eq!(found, vec![Ipv4Addr::LOCALHOST]);
    assert!(started.elapsed() < Duration::from_secs(3));
}
