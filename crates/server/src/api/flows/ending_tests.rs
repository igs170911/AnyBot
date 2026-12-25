//! How a card's end decides the run, through HTTP and on the real agent, with
//! a service that answers by a rule: a Bot that says nothing, did not check
//! its work, was stopped or was refused, a model that fails, and stopping and
//! going on with a run.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::Router;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use serde_json::{Value, json};

use super::super::flow_schedule::tests::{scheduled, time_comes, with_state};
use super::super::flows::tests::{login, put};
use super::tests::{bot, flow, settled};
use crate::test_support::Client;

/// What the service does with one question.
enum Says {
    Text(&'static str),
    Call(&'static str, Value),
    /// Never answers.
    Nothing,
    Refuse,
}

fn chunk(delta: &Value, finish: &str) -> Response {
    let body = json!({ "choices": [{ "delta": delta, "finish_reason": finish }] });
    let text = format!("data: {body}\n\ndata: [DONE]\n\n");
    ([(header::CONTENT_TYPE, "text/event-stream")], text).into_response()
}

/// A service whose answers `rule` decides from the request; what it was asked is kept.
async fn service(
    rule: impl Fn(&Value) -> Says + Send + Sync + 'static,
) -> (String, Arc<Mutex<Vec<Value>>>) {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = seen.clone();
    let rule = Arc::new(rule);
    let answer = move |axum::Json(b): axum::Json<Value>| {
        let said = rule(&b);
        log.lock().unwrap().push(b);
        async move {
            match said {
                Says::Text(t) => chunk(&json!({ "content": t }), "stop"),
                Says::Call(name, args) => {
                    let f = json!({ "name": name, "arguments": args.to_string() });
                    let call = json!({ "index": 0, "id": "c1", "type": "function", "function": f });
                    chunk(&json!({ "tool_calls": [call] }), "tool_calls")
                }
                Says::Nothing => std::future::pending().await,
                Says::Refuse => (StatusCode::UNAUTHORIZED, "{}").into_response(),
            }
        }
    };
    let app = Router::new().route("/v1/chat/completions", post(answer));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}/v1", listener.local_addr().unwrap());
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    (base, seen)
}

async fn provider(c: &mut Client, base: &str) -> i64 {
    let body = json!({ "name": "s", "protocol": "openai", "base_url": base, "key": "k" });
    let r = c.post("/api/providers", body).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json);
    r.json["id"].as_i64().unwrap()
}

/// A Bot on the service, working in a folder of the test's own.
async fn bot_on(c: &mut Client, provider: i64, name: &str) -> i64 {
    let b = bot(c, name).await;
    let models = json!({ "main": { "provider_id": provider, "model": "m" } });
    let r = put(c, &format!("/api/bots/{b}/models"), models).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json);
    let work = anybot_store::scratch::dir("server-tests", "flow-ending-work");
    set(c, b, "bot.work_dir", json!(work.display().to_string())).await;
    set(c, b, "bot.tools.files", json!(true)).await;
    b
}

async fn set(c: &mut Client, bot: i64, key: &str, value: Value) {
    let url = format!("/api/settings/{key}?bot={bot}");
    let r = put(c, &url, json!({ "value": value })).await;
    assert_eq!(r.status, StatusCode::OK, "{key}: {}", r.json);
}

/// A run's step at card `node`.
fn step(run: &Value, node: i64) -> &Value {
    run["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["node"] == node)
        .unwrap_or(&Value::Null)
}

/// Trigger, the Bot, then words that must not go out when the Bot did not make it.
fn bot_then_output(b: i64) -> Value {
    json!({ "nodes": [{ "id": 1, "type": "trigger" },
                      { "id": 2, "type": "bot", "bot": b, "task": "做事" },
                      { "id": 3, "type": "output", "bot": b, "text": "{結果}" }],
            "edges": [{ "from": 1, "to": 2 }, { "from": 2, "to": 3 }] })
}

async fn start(c: &mut Client, flow: i64) -> i64 {
    let r = c.post(&format!("/api/flows/{flow}/run"), json!({})).await;
    r.json["run_id"].as_i64().unwrap()
}

/// The run failed at card 2 for this reason, and card 3 was never done.
fn failed_with(run: &Value, code: &str) {
    assert_eq!(run["state"], "failed", "{run}");
    assert!(run["why"].as_str().unwrap().contains(code), "{run}");
    assert_eq!(step(run, 2)["state"], "failed", "{run}");
    assert_ne!(step(run, 3)["state"], "done", "{run}");
}

/// Wait until `ready` holds of the newest run.
async fn until(c: &mut Client, flow: i64, ready: impl Fn(&Value) -> bool) -> Value {
    for _ in 0..1000 {
        let r = c.get(&format!("/api/flows/{flow}/runs")).await.json["runs"][0].clone();
        if ready(&r) {
            return r;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    unreachable!("the run never got there")
}

fn working(run: &Value) -> bool {
    step(run, 2)["thread_id"].is_i64()
}

/// The first event of this kind in the conversation, if there is one by now.
async fn event_of(c: &Client, thread: i64, kind: &str) -> Option<Value> {
    let all = c.db.thread_history(thread).await.unwrap();
    let e = all.into_iter().find(|e| e.data.kind == kind)?;
    Some(serde_json::from_str(&e.data.body).unwrap())
}

/// Like [`event_of`], waiting for it.
async fn happened(c: &Client, thread: i64, kind: &str) -> Value {
    for _ in 0..1000 {
        if let Some(b) = event_of(c, thread, kind).await {
            return b;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    unreachable!("no {kind}")
}

fn asked_with_tools(b: &Value) -> bool {
    b["tools"].is_array()
}

// FR-wf-5, FR-wf-16
#[tokio::test]
async fn a_bot_that_says_nothing_fails_the_run() {
    let mut c = login("flows_end_silent").await;
    let (base, _) = service(|_| Says::Text("")).await;
    let p = provider(&mut c, &base).await;
    let b = bot_on(&mut c, p, "啞巴").await;
    let id = flow(&mut c, bot_then_output(b)).await;
    start(&mut c, id).await;
    failed_with(&settled(&mut c, id, 30).await, "flow_bot_no_answer");
}

// FR-wf-5, INV-rule-3
#[tokio::test]
async fn a_bot_that_did_not_check_its_change_fails_the_run_instead_of_passing_it_on() {
    let mut c = login("flows_end_unverified").await;
    let (base, _) = service(|b| {
        let edited = b.to_string().contains("\"tool_call_id\"");
        if edited || !asked_with_tools(b) {
            Says::Text("改好了")
        } else {
            let args = json!({ "path": "報告.txt", "old_text": "", "new_text": "內容" });
            Says::Call("edit_file", args)
        }
    })
    .await;
    let p = provider(&mut c, &base).await;
    let b = bot_on(&mut c, p, "粗心").await;
    set(&mut c, b, "bot.permission_mode", json!("allow_all")).await;
    let id = flow(&mut c, bot_then_output(b)).await;
    start(&mut c, id).await;
    failed_with(&settled(&mut c, id, 30).await, "flow_bot_unverified");
}

// FR-wf-5
#[tokio::test]
async fn stopping_the_bots_conversation_fails_its_card() {
    let mut c = login("flows_end_stopped").await;
    let (base, _) = service(|_| Says::Nothing).await;
    let p = provider(&mut c, &base).await;
    let b = bot_on(&mut c, p, "慢郎中").await;
    let id = flow(&mut c, bot_then_output(b)).await;
    start(&mut c, id).await;
    let r = until(&mut c, id, working).await;
    let thread = step(&r, 2)["thread_id"].as_i64().unwrap();
    let r = c
        .post(&format!("/api/threads/{thread}/stop"), json!({}))
        .await;
    assert_eq!(r.json["stopped"], true, "{}", r.json);
    failed_with(&settled(&mut c, id, 30).await, "flow_bot_stopped");
}

// FR-wf-6
#[tokio::test]
async fn a_model_card_whose_service_refuses_fails_with_the_services_reason() {
    let mut c = login("flows_end_model").await;
    let (base, _) = service(|_| Says::Refuse).await;
    let p = provider(&mut c, &base).await;
    let b = bot(&mut c, "收件人").await;
    let mut g = bot_then_output(b);
    g["nodes"][1] =
        json!({ "id": 2, "type": "model", "provider_id": p, "model": "m", "prompt": "hi" });
    let id = flow(&mut c, g).await;
    start(&mut c, id).await;
    let r = settled(&mut c, id, 30).await;
    failed_with(&r, "flow_model_failed");
    assert!(r["why"].as_str().unwrap().contains("auth"), "{r}");
}

// FR-wf-15
#[tokio::test]
async fn stopping_a_run_stops_the_bot_that_works_in_it() {
    let mut c = login("flows_end_stop_run").await;
    let (base, _) = service(|_| Says::Nothing).await;
    let p = provider(&mut c, &base).await;
    let b = bot_on(&mut c, p, "慢郎中").await;
    let id = flow(&mut c, bot_then_output(b)).await;
    let run = start(&mut c, id).await;
    let r = until(&mut c, id, working).await;
    let thread = step(&r, 2)["thread_id"].as_i64().unwrap();
    let r = c
        .post(&format!("/api/flow-runs/{run}/stop"), json!({}))
        .await;
    assert_eq!((r.status, &r.json["ok"]), (StatusCode::OK, &json!(true)));
    let r = settled(&mut c, id, 30).await;
    assert_eq!(r["state"], "stopped", "{r}");
    assert!(r["why"].as_str().unwrap().contains("flow_stopped"), "{r}");
    assert_ne!(step(&r, 3)["state"], "done", "{r}");
    // its conversation is not left working (and spending) behind it
    let end = happened(&c, thread, "turn.ended").await;
    assert_eq!(end["reason"], "stopped");
}

/// Let everything that is due run; what it writes is stored before this returns
/// (writes are done one by one, in order).
async fn settle(c: &Client) {
    for _ in 0..100 {
        tokio::task::yield_now().await;
    }
    anybot_store::scratch::older(&c.db, 0).await.unwrap();
}

/// How many times a Bot was asked (titles have no tools).
fn turns(seen: &Mutex<Vec<Value>>) -> usize {
    let seen = seen.lock().unwrap();
    seen.iter().filter(|b| asked_with_tools(b)).count()
}

// FR-wf-17
#[tokio::test]
async fn a_run_a_restart_cut_off_goes_on_from_the_card_it_was_at() {
    let (mut c, state) = with_state("flows_end_resume").await;
    let (base, seen) = service(|_| Says::Text("三則新聞")).await;
    let p = provider(&mut c, &base).await;
    let b = bot_on(&mut c, p, "研究助理").await;
    let id = flow(&mut c, bot_then_output(b)).await;
    let run = start(&mut c, id).await;
    assert_eq!(settled(&mut c, id, 30).await["state"], "done");
    let url = format!("/api/flow-runs/{run}/resume");
    let r = c.post(&url, json!({})).await;
    assert_eq!(
        r.status,
        StatusCode::CONFLICT,
        "a run that is over has nothing to go on with: {}",
        r.json
    );
    // what the log holds when AnyBot is killed while the output is underway
    let cut = [
        (
            "flow.run",
            json!({ "run_id": run, "flow_id": id, "state": "running" }),
        ),
        (
            "flow.step",
            json!({ "run_id": run, "node": 3, "state": "running" }),
        ),
    ];
    for (kind, body) in cut {
        let e = anybot_store::NewEvent::new(kind, "flow", body.to_string());
        state.db().append(e).await.unwrap();
    }
    state.flows().boot().await.unwrap();
    let r = until(&mut c, id, |r| r["state"] == "interrupted").await;
    assert_eq!(step(&r, 3)["state"], "interrupted", "{r}");
    let asked = turns(&seen);
    let r = c.post(&url, json!({})).await;
    assert_eq!((r.status, &r.json["ok"]), (StatusCode::OK, &json!(true)));
    let r = settled(&mut c, id, 30).await;
    assert_eq!(r["state"], "done", "{r}");
    assert_eq!(step(&r, 3)["state"], "done", "{r}");
    assert_eq!(turns(&seen), asked, "the Bot is not asked a second time");
}

// FR-sch-7
#[tokio::test]
async fn a_scheduled_bot_whose_card_nobody_answers_is_refused_and_goes_on() {
    let (mut c, state) = with_state("flows_end_unattended").await;
    let (base, seen) = service(|b| {
        if b.to_string().contains("\"tool_call_id\"") || !asked_with_tools(b) {
            Says::Text("部署沒有做：沒有人同意。")
        } else {
            Says::Call("shell", json!({ "command": "make deploy" }))
        }
    })
    .await;
    let p = provider(&mut c, &base).await;
    let b = bot_on(&mut c, p, "夜班").await;
    set(&mut c, b, "bot.permission_mode", json!("ask_all")).await;
    let id = flow(&mut c, scheduled(b, "半夜部署")).await;
    time_comes(&state, id).await;
    let r = until(&mut c, id, working).await;
    let thread = step(&r, 2)["thread_id"].as_i64().unwrap();
    happened(&c, thread, "gate.asked").await;
    // the card is written a moment before its half hour starts to count
    settle(&c).await;
    // nobody is there: half an hour goes by
    tokio::time::pause();
    tokio::time::advance(Duration::from_secs(29 * 60)).await;
    tokio::time::resume();
    settle(&c).await;
    assert!(
        event_of(&c, thread, "gate.answered").await.is_none(),
        "it still waits just before the time is up"
    );
    tokio::time::pause();
    tokio::time::advance(Duration::from_secs(2 * 60)).await;
    tokio::time::resume();
    let r = settled(&mut c, id, 30).await;
    let end = event_of(&c, thread, "gate.answered").await.unwrap();
    assert_eq!(end["choice"], "timeout");
    assert_eq!(r["state"], "done", "the Bot goes on without it: {r}");
    assert!(
        step(&r, 2)["output"]
            .as_str()
            .unwrap()
            .contains("部署沒有做")
    );
    let told = seen.lock().unwrap();
    assert!(
        told.iter()
            .any(|b| b.to_string().contains("no answer in time")),
        "the Bot is told why"
    );
}
