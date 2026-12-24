//! Tests of the sign-in to an MCP server against the fake one, which asks for it (never a real service).

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};

use axum::http::StatusCode;
use serde_json::{Value, json};

use super::tests::{bot, fake, login};
use crate::test_support::Client;

struct Service(Child, String);

impl Drop for Service {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn service() -> Service {
    let mut child = Command::new(fake())
        .args(["--http", "--oauth"])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut line = String::new();
    BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    let port = line.trim().trim_start_matches("PORT=").to_owned();
    Service(child, format!("http://127.0.0.1:{port}/mcp"))
}

/// Start signing in and go to the service's page (it says yes at once): the key, and the way back.
async fn go(c: &mut Client, body: Value) -> (String, String) {
    let r = c.post("/api/mcp/sign-in", body).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    let stay = reqwest::Client::builder().redirect(reqwest::redirect::Policy::none());
    let page = r.json["page"].as_str().unwrap();
    let seen = stay.build().unwrap().get(page).send().await.unwrap();
    let back = seen.headers()["location"].to_str().unwrap().to_owned();
    (r.json["key"].as_str().unwrap().to_owned(), back)
}

#[tokio::test]
async fn one_press_makes_the_server_signed_in_and_given_to_the_only_bot() {
    let web = service();
    let (mut c, state) = login("mcp-sign-in").await;
    let only = bot(&mut c, "A").await;
    let body = json!({"name": "notes", "url": web.1});
    let (key, back) = go(&mut c, body.clone()).await;
    let ask = format!("/api/mcp/sign-in/{key}");
    assert_eq!(c.get(&ask).await.json, json!({"server": null}));

    // the browser comes back by itself; no login of AnyBot goes with it
    let mut nobody = Client::with_state(state.db().clone(), state.clone());
    let path = back.strip_prefix("http://localhost:7700").unwrap();
    let done = nobody.get(path).await;
    assert_eq!(done.status, StatusCode::OK, "{}", done.text);
    let id = c.get(&ask).await.json["server"].as_i64().unwrap();
    let row = c.get("/api/mcp").await.json["servers"][0].clone();
    assert_eq!(
        (&row["id"], &row["signed_in"], &row["name"], &row["bots"]),
        (&json!(id), &json!(true), &json!("notes"), &json!([only]))
    );
    let tested = c.post(&format!("/api/mcp/{id}/test"), json!({})).await;
    assert_eq!(tested.status, StatusCode::OK, "{}", tested.text);
    // the way back works once, and the page says so
    let again = nobody.get(path).await;
    assert_eq!(again.status, StatusCode::BAD_REQUEST);

    // a second account of the same service gets a name of its own; its tokens never leave
    let (_, back) = go(&mut c, body).await;
    let pasted = c
        .post("/api/mcp/sign-in/back", json!({ "url": back }))
        .await;
    assert_eq!(pasted.json["name"], "notes-2", "{}", pasted.text);
    let all = c.get("/api/mcp").await.text;
    assert!(!all.contains("access-token") && !all.contains("renewal-token"));
}

// INV-mcp-2
#[tokio::test]
async fn a_server_that_moved_while_signing_in_does_not_get_the_tokens() {
    let web = service();
    let (mut c, _state) = login("mcp-sign-in-moved").await;
    let made = c
        .post(
            "/api/mcp",
            json!({"name": "notes", "transport": "http", "url": web.1}),
        )
        .await;
    let id = made.json["id"].as_i64().unwrap();
    let asks = c.post(&format!("/api/mcp/{id}/test"), json!({})).await;
    assert_eq!(
        (asks.status, asks.json["code"].as_str()),
        (StatusCode::CONFLICT, Some("mcp_sign_in"))
    );
    let (_, back) = go(&mut c, json!({ "id": id })).await;
    let moved = json!({"url": "http://127.0.0.1:9/other"});
    c.send(
        axum::http::Method::PATCH,
        &format!("/api/mcp/{id}"),
        Some(moved),
        &[],
    )
    .await;
    let r = c
        .post("/api/mcp/sign-in/back", json!({ "url": back }))
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.text);
    assert_eq!(
        c.get("/api/mcp").await.json["servers"][0]["signed_in"],
        false
    );
}

#[tokio::test]
async fn what_cannot_be_signed_in_to_says_why() {
    let (mut c, state) = login("mcp-sign-in-bad").await;
    let bad = c
        .post(
            "/api/mcp/sign-in",
            json!({"name": "notes", "url": "ftp://x"}),
        )
        .await;
    assert_eq!(bad.json["code"], "mcp_bad_config");
    let none = c.post("/api/mcp/sign-in", json!({"id": 99})).await;
    assert_eq!(none.status, StatusCode::NOT_FOUND);
    let lost = c.get("/api/mcp/sign-in/nothing").await;
    assert_eq!(lost.json["code"], "mcp_sign_in_lost");
    let mut nobody = Client::with_state(state.db().clone(), state.clone());
    let page = nobody
        .send(
            axum::http::Method::GET,
            "/oauth/callback?state=x&error=%3Cb%3E",
            None,
            &[("accept-language", "en-US")],
        )
        .await;
    assert_eq!(page.status, StatusCode::BAD_REQUEST);
    assert!(page.text.contains("Not connected"), "{}", page.text);
    assert_eq!(
        nobody.post("/api/mcp/sign-in", json!({})).await.status,
        StatusCode::UNAUTHORIZED
    );
}
