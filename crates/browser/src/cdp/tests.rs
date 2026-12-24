//! The client against a scripted DevTools endpoint.

use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio::net::TcpListener;
use tokio_tungstenite::tungstenite::Message;

use std::time::Duration;

use super::*;

/// An endpoint that answers `Echo` with its params, `Fail` with an error, and
/// sends an event before answering `Ping`.
async fn endpoint() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let (sock, _) = listener.accept().await.unwrap();
        let mut ws = tokio_tungstenite::accept_async(sock).await.unwrap();
        while let Some(Ok(Message::Text(t))) = ws.next().await {
            let v: Value = serde_json::from_str(t.as_str()).unwrap();
            let id = v["id"].clone();
            let reply = match v["method"].as_str().unwrap() {
                "Fail" => json!({ "id": id, "error": { "message": "nope" } }),
                "Ping" => {
                    let ev = json!({ "method": "Page.loadEventFired", "params": {"t": 1}, "sessionId": "S1" });
                    ws.send(Message::text(ev.to_string())).await.unwrap();
                    json!({ "id": id, "result": {} })
                }
                "Hang" => continue,
                _ => json!({ "id": id, "result": v["params"], "sessionId": v["sessionId"] }),
            };
            ws.send(Message::text(reply.to_string())).await.unwrap();
        }
    });
    format!("ws://{addr}")
}

#[tokio::test]
async fn a_command_gets_its_own_answer_and_errors_come_back_as_errors() {
    let cdp = Cdp::connect(&endpoint().await).await.unwrap();
    let r = cdp.call("Echo", json!({"a": 1}), None).await.unwrap();
    assert_eq!(r, json!({"a": 1}));
    let e = cdp.call("Fail", json!({}), Some("S")).await.unwrap_err();
    assert!(e.to_string().contains("nope"));
}

#[tokio::test]
async fn events_reach_every_subscriber_with_their_session() {
    let cdp = Cdp::connect(&endpoint().await).await.unwrap();
    let mut a = cdp.subscribe();
    let mut b = cdp.subscribe();
    cdp.call("Ping", json!({}), None).await.unwrap();
    for rx in [&mut a, &mut b] {
        let ev = rx.recv().await.unwrap();
        assert_eq!(ev.method, "Page.loadEventFired");
        assert_eq!(ev.session.as_deref(), Some("S1"));
        assert_eq!(ev.params["t"], 1);
    }
}

#[tokio::test]
async fn a_command_that_never_answers_times_out() {
    let cdp = Cdp::connect(&endpoint().await).await.unwrap();
    let cdp = cdp.with_timeout(Duration::from_millis(200));
    let e = cdp.call("Hang", json!({}), None).await.unwrap_err();
    assert!(matches!(e, Error::Timeout(m) if m == "Hang"));
}

#[tokio::test]
async fn a_lost_connection_fails_waiting_commands_and_marks_it_closed() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let (sock, _) = listener.accept().await.unwrap();
        let mut ws = tokio_tungstenite::accept_async(sock).await.unwrap();
        let _ = ws.next().await;
        drop(ws);
    });
    let cdp = Cdp::connect(&format!("ws://{addr}")).await.unwrap();
    let e = cdp.call("Anything", json!({}), None).await.unwrap_err();
    assert!(matches!(e, Error::Closed));
}

// INV-br-1: every command after the end is told so at once, not after the longest wait
#[tokio::test]
async fn after_the_connection_ended_no_command_is_waited_for() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let (sock, _) = listener.accept().await.unwrap();
        let mut ws = tokio_tungstenite::accept_async(sock).await.unwrap();
        let _ = ws.next().await;
    });
    let cdp = Cdp::connect(&format!("ws://{addr}")).await.unwrap();
    assert!(cdp.call("Echo", json!({}), None).await.is_err());
    for _ in 0..3 {
        let said = tokio::time::timeout(
            Duration::from_secs(2),
            cdp.call("Echo", json!({}), Some("S")),
        );
        assert!(matches!(said.await, Ok(Err(Error::Closed))));
    }
}
