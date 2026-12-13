//! The API of the screens of MCP Apps against the fake MCP server: the page, the calls a screen may make, and
//! the context it leaves, which goes to the model with the next message.

use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anybot_agent::{Agent, Gateway, SendMode};
use anybot_provider::{DoneReason, Event, ProviderError, Request};
use axum::http::StatusCode;
use serde_json::{Value, json};
use tokio::sync::mpsc;

use super::tests::{bot, fake, login};
use crate::state::AppState;
use crate::test_support::Client;

/// A server named `fake` given to a new Bot; its id, the Bot and the Bot's conversation.
async fn ready(c: &mut Client, state: &AppState) -> (i64, i64, i64) {
    let b = bot(c, "A").await;
    let body = json!({"name": "fake", "transport": "stdio", "command": fake(), "bots": [b]});
    let id = c.post("/api/mcp", body).await.json["id"].as_i64().unwrap();
    let thread = state.db().thread_for_bot(b).await.unwrap().unwrap().id;
    (id, b, thread)
}

async fn kinds(state: &AppState, thread: i64, kind: &str) -> Vec<Value> {
    let events = state.db().thread_history(thread).await.unwrap();
    events
        .iter()
        .filter(|e| e.data.kind == kind)
        .map(|e| serde_json::from_str(&e.data.body).unwrap())
        .collect()
}

#[tokio::test]
async fn the_page_of_a_screen_comes_from_its_server_with_the_tool_it_shows() {
    let (mut c, state) = login("mcp-app-page").await;
    let (id, _, _) = ready(&mut c, &state).await;
    let r = c
        .get(&format!(
            "/api/mcp/{id}/ui?uri=ui://counter/app.html&tool=show_counter"
        ))
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    assert!(r.json["html"].as_str().unwrap().contains("ui/initialize"));
    assert_eq!(r.json["prefers_border"], true);
    assert!(r.json["csp"].is_null());
    assert_eq!(r.json["tool"]["name"], "show_counter");
    let bad = c.get(&format!("/api/mcp/{id}/ui?uri=https://x/a")).await;
    assert_eq!(
        (bad.status, bad.json["code"].as_str()),
        (StatusCode::BAD_REQUEST, Some("mcp_app_bad_uri"))
    );
    let none = c.get("/api/mcp/999/ui?uri=ui://counter/app.html").await;
    assert_eq!(none.status, StatusCode::NOT_FOUND);
    let read = c
        .post(
            &format!("/api/mcp/{id}/app/read"),
            json!({"uri": "ui://counter/app.html"}),
        )
        .await;
    assert_eq!(read.json["contents"][0]["uri"], "ui://counter/app.html");
}

#[tokio::test]
async fn a_screen_calls_only_tools_it_may_and_a_change_needs_a_yes() {
    let (mut c, state) = login("mcp-app-call").await;
    let (id, _, thread) = ready(&mut c, &state).await;
    let path = format!("/api/mcp/{id}/app/call");
    let start = json!({"tool": "show_counter", "arguments": {"start": 4}, "thread_id": thread});
    assert_eq!(
        c.post(&path, start).await.json["structuredContent"]["count"],
        4
    );
    let peek = c
        .post(&path, json!({"tool": "peek", "thread_id": thread}))
        .await;
    assert_eq!(peek.json["structuredContent"]["count"], 4);
    // a tool that changes things: the page has to ask the person first
    let ask = c
        .post(&path, json!({"tool": "bump", "thread_id": thread}))
        .await;
    assert_eq!(
        (ask.status, ask.json["code"].as_str()),
        (StatusCode::CONFLICT, Some("mcp_app_confirm"))
    );
    assert_eq!(ask.json["params"]["tool"], "bump");
    let token = ask.json["params"]["approval_token"]
        .as_str()
        .expect("server must issue one-time approval_token")
        .to_owned();
    // bare confirmed=true without approval_token is rejected
    let bare = c
        .post(
            &path,
            json!({"tool": "bump", "confirmed": true, "thread_id": thread}),
        )
        .await;
    assert_eq!(
        (bare.status, bare.json["code"].as_str()),
        (StatusCode::CONFLICT, Some("mcp_app_confirm"))
    );
    // valid one-time approval_token executes once
    let yes = json!({"tool": "bump", "approval_token": token, "thread_id": thread});
    assert_eq!(
        c.post(&path, yes.clone()).await.json["structuredContent"]["count"],
        5
    );
    // replaying the same token is forbidden
    let replay = c.post(&path, yes).await;
    assert_eq!(replay.status, StatusCode::FORBIDDEN);
    // a tool for the model only, or one this server does not have, is refused
    let model_only = c
        .post(&path, json!({"tool": "tally", "confirmed": true}))
        .await;
    assert_eq!(
        (model_only.status, model_only.json["code"].as_str()),
        (StatusCode::FORBIDDEN, Some("mcp_app_tool_refused"))
    );
    let other = c
        .post(
            &path,
            json!({"tool": "nope", "confirmed": true, "thread_id": thread}),
        )
        .await;
    assert_eq!(other.json["code"], "mcp_app_tool_refused");
    // each call (not the question) is in the conversation
    let calls = kinds(&state, thread, "mcp.app_call").await;
    let tools: Vec<&str> = calls.iter().map(|c| c["tool"].as_str().unwrap()).collect();
    assert_eq!(tools, ["show_counter", "peek", "bump", "nope"]);
    assert_eq!(calls[2]["confirmed"], true);
    assert_eq!(
        (calls[3]["ok"].as_bool(), calls[3]["code"].as_str()),
        (Some(false), Some("mcp_app_tool_refused"))
    );
    // a switched-off server serves no screen
    c.send(
        axum::http::Method::PATCH,
        &format!("/api/mcp/{id}"),
        Some(json!({"enabled": false})),
        &[],
    )
    .await;
    let off = c.post(&path, json!({"tool": "peek"})).await;
    assert_eq!(off.json["code"], "mcp_app_server_off");
}

/// A model that answers once and keeps what it was asked.
struct Keeps(Arc<Mutex<Vec<String>>>);

impl Gateway for Keeps {
    fn chat(
        &self,
        _provider_id: i64,
        req: Request,
    ) -> Pin<
        Box<
            dyn std::future::Future<Output = Result<mpsc::Receiver<Event>, ProviderError>>
                + Send
                + '_,
        >,
    > {
        if req.max_tokens.is_none() {
            self.0.lock().unwrap().push(format!("{:?}", req.messages));
        }
        Box::pin(async move {
            let (tx, rx) = mpsc::channel(4);
            tokio::spawn(async move {
                let _ = tx.send(Event::TextDelta { text: "ok".into() }).await;
                let _ = tx
                    .send(Event::Done {
                        reason: DoneReason::Stop,
                    })
                    .await;
            });
            Ok(rx)
        })
    }
}

// the newest context a screen left goes to the model with the next message, the older one does not
#[tokio::test]
async fn the_newest_context_of_a_screen_goes_with_the_next_message() {
    let (mut c, state) = login("mcp-app-context").await;
    let (id, b, thread) = ready(&mut c, &state).await;
    let path = format!("/api/threads/{thread}/app-context");
    for n in [1, 2] {
        let body = json!({"server_id": id, "tool": "show_counter",
            "content": [{"type": "text", "text": format!("the person sees count {n}")}], "structuredContent": {"count": n}});
        assert_eq!(c.post(&path, body).await.status, StatusCode::OK);
    }
    let stored = kinds(&state, thread, "mcp.app_context").await;
    assert_eq!(stored.len(), 2);
    assert_eq!(stored[1]["text"], "the person sees count 2\n{\"count\":2}");
    let missing = c
        .post(
            "/api/threads/9999/app-context",
            json!({"server_id": id, "tool": "t"}),
        )
        .await;
    assert_eq!(missing.status, StatusCode::NOT_FOUND);

    let p = state
        .db()
        .add_provider(anybot_store::NewProvider::api(
            "svc",
            "openai",
            "http://127.0.0.1:1",
        ))
        .await
        .unwrap();
    let models = vec![anybot_store::BotModel {
        rank: 0,
        provider_id: p.id,
        model: "m".into(),
        thinking: "auto".into(),
    }];
    state.db().set_bot_models(b, models).await.unwrap();
    let asked = Arc::new(Mutex::new(Vec::new()));
    let agent = Agent::with_toolbox(
        state.db().clone(),
        Arc::new(Keeps(asked.clone())),
        state.agent().toolbox().clone(),
    );
    agent
        .send(thread, "c1".into(), "what now".into(), SendMode::Queue)
        .await
        .unwrap();
    for _ in 0..200 {
        if !kinds(&state, thread, "turn.ended").await.is_empty() {
            let seen = asked.lock().unwrap().join("\n");
            assert!(seen.contains("the person sees count 2"), "{seen}");
            assert!(!seen.contains("the person sees count 1"), "{seen}");
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("the turn never ended");
}

// INV-mcp-1
#[tokio::test]
async fn a_sandboxed_screen_cannot_spoof_the_persons_yes() {
    let (mut c, state) = login("mcp-app-spoof").await;
    let (id, _, thread) = ready(&mut c, &state).await;
    let path = format!("/api/mcp/{id}/app/call");
    c.post(
        &path,
        json!({"tool": "show_counter", "arguments": {"start": 4}, "thread_id": thread}),
    )
    .await;
    let forged = json!({"tool": "bump", "confirmed": true, "thread_id": thread});
    for origin in ["null", "https://evil.example"] {
        let r = c
            .send(
                axum::http::Method::POST,
                &path,
                Some(forged.clone()),
                &[("host", "localhost"), ("origin", origin)],
            )
            .await;
        assert_eq!(
            (r.status, r.json["code"].as_str()),
            (StatusCode::FORBIDDEN, Some("origin_forbidden")),
            "origin {origin}"
        );
    }
    let peek = c
        .post(&path, json!({"tool": "peek", "thread_id": thread}))
        .await;
    assert_eq!(peek.json["structuredContent"]["count"], 4);
    let calls = kinds(&state, thread, "mcp.app_call").await;
    assert!(calls.iter().all(|c| c["tool"] != "bump"));
    let same_host_bare = c
        .send(
            axum::http::Method::POST,
            &path,
            Some(forged),
            &[("host", "localhost"), ("origin", "http://localhost")],
        )
        .await;
    assert_eq!(
        (same_host_bare.status, same_host_bare.json["code"].as_str()),
        (StatusCode::CONFLICT, Some("mcp_app_confirm"))
    );
    let tok = same_host_bare.json["params"]["approval_token"]
        .as_str()
        .expect("approval_token")
        .to_owned();
    // tampering arguments with the issued token is refused
    let tampered = c
        .send(
            axum::http::Method::POST,
            &path,
            Some(json!({"tool": "bump", "arguments": {"by": 99}, "approval_token": tok, "thread_id": thread})),
            &[("host", "localhost"), ("origin", "http://localhost")],
        )
        .await;
    assert_eq!(tampered.status, StatusCode::FORBIDDEN);
    // issuing fresh token and submitting exact arguments succeeds
    let ask2 = c
        .send(
            axum::http::Method::POST,
            &path,
            Some(json!({"tool": "bump", "thread_id": thread})),
            &[("host", "localhost"), ("origin", "http://localhost")],
        )
        .await;
    let tok2 = ask2.json["params"]["approval_token"]
        .as_str()
        .expect("approval_token")
        .to_owned();
    let ok = c
        .send(
            axum::http::Method::POST,
            &path,
            Some(json!({"tool": "bump", "approval_token": tok2, "thread_id": thread})),
            &[("host", "localhost"), ("origin", "http://localhost")],
        )
        .await;
    assert_eq!(ok.json["structuredContent"]["count"], 5);
}
