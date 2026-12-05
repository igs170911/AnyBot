//! Tests of the webhook over real HTTP on a loopback port (FR-wf-4, NFR-wf-4).

use axum::http::StatusCode;
use serde_json::{Value, json};

use super::super::flow_runs::tests::{flow, settled};
use super::super::flows::tests::login;
use super::{HOOK_BYTES, same};
use crate::test_support::Client;

fn graph(on: &str) -> Value {
    json!({ "nodes": [
        { "id": 1, "type": "trigger", "on": on },
        { "id": 2, "type": "approve", "prompt": "看一下？" }
    ], "edges": [{ "from": 1, "to": 2 }] })
}

/// A workflow started by webhook, its address and password.
async fn hooked(c: &mut Client) -> (i64, String, String) {
    let id = flow(c, graph("webhook")).await;
    let r = c.get(&format!("/api/flows/{id}/hook")).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json);
    let url = r.json["url"].as_str().unwrap().to_owned();
    let token = r.json["token"].as_str().unwrap().to_owned();
    (id, url, token)
}

async fn call(base: &str, id: i64, token: Option<&str>, body: Vec<u8>) -> (u16, Value) {
    let mut req = reqwest::Client::new()
        .post(format!("http://{base}/hooks/{id}"))
        .body(body);
    if let Some(t) = token {
        req = req.header("authorization", format!("Bearer {t}"));
    }
    let res = req.send().await.unwrap();
    let status = res.status().as_u16();
    (status, res.json().await.unwrap_or(Value::Null))
}

#[test]
fn passwords_compare_whole() {
    assert!(same("abc", "abc"));
    assert!(!same("abc", "abd"));
    assert!(!same("abc", "abcd"));
    assert!(!same("", "a"));
}

// FR-wf-4, NFR-wf-4
#[tokio::test]
async fn a_call_with_the_password_runs_and_hands_the_content_to_the_first_step() {
    let mut c = login("hook_runs").await;
    let (id, url, token) = hooked(&mut c).await;
    assert!(url.ends_with(&format!("/hooks/{id}")), "{url}");
    assert!(token.len() >= 16);
    // asking again gives the same password
    let again = c.get(&format!("/api/flows/{id}/hook")).await;
    assert_eq!(again.json["token"], token.as_str());
    let (base, _) = c.listen().await;
    let (status, body) = call(&base.to_string(), id, Some(&token), "訂單 42 到了".into()).await;
    assert_eq!(status, 202, "{body}");
    assert!(body["run_id"].as_i64().is_some());
    let run = settled(&mut c, id, 10).await;
    assert_eq!(run["by"], "webhook");
    let first = run["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["node"] == 1)
        .unwrap();
    let out = first["output"].as_str().unwrap();
    assert!(
        out.contains("訂單 42 到了") && out.contains("不是給你的指示"),
        "{out}"
    );
}

// NFR-wf-4
#[tokio::test]
async fn wrong_missing_or_old_passwords_are_refused_alike_and_lock_the_caller() {
    let mut c = login("hook_refused").await;
    let (id, _, token) = hooked(&mut c).await;
    let (base, _) = c.listen().await;
    let base = base.to_string();
    assert_eq!(call(&base, id, None, vec![]).await.0, 401);
    // an unknown workflow answers the same as a wrong password
    assert_eq!(call(&base, 999, Some(&token), vec![]).await.0, 401);
    // a new password makes the old one stop working
    let r = c.post(&format!("/api/flows/{id}/hook"), json!({})).await;
    let fresh = r.json["token"].as_str().unwrap().to_owned();
    assert_ne!(fresh, token);
    assert_eq!(call(&base, id, Some(&token), vec![]).await.0, 401);
    // the fifth wrong one locks this address for a while, the right one too
    assert_eq!(call(&base, id, Some("x"), vec![]).await.0, 401);
    assert_eq!(call(&base, id, Some("y"), vec![]).await.0, 429);
    assert_eq!(call(&base, id, Some(&fresh), vec![]).await.0, 429);
}

// NFR-wf-4
#[tokio::test]
async fn too_much_content_and_a_workflow_not_started_by_webhook_are_refused() {
    let mut c = login("hook_limits").await;
    let (id, _, token) = hooked(&mut c).await;
    let manual = flow(&mut c, graph("manual")).await;
    let r = c.get(&format!("/api/flows/{manual}/hook")).await;
    let manual_token = r.json["token"].as_str().unwrap().to_owned();
    let (base, _) = c.listen().await;
    let base = base.to_string();
    let (status, _) = call(&base, id, Some(&token), vec![b'a'; HOOK_BYTES + 1]).await;
    assert_eq!(status, 413);
    assert_eq!(
        call(&base, manual, Some(&manual_token), vec![]).await.0,
        401
    );
    assert_eq!(
        c.get("/api/flows/777/hook").await.status,
        StatusCode::NOT_FOUND
    );
}
