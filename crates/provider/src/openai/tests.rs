//! Tests of the OpenAI adapter against a scripted fake server.

use std::time::Duration;

use serde_json::Value;
use tokio::sync::mpsc::Receiver;

use crate::test_support::{Fake, Reply};
use crate::*;

const STREAM: &str = include_str!("../../tests/fixtures/chat_stream.sse");
const MODELS: &str = include_str!("../../tests/fixtures/models.json");

fn client(base: &str, timeouts: Timeouts) -> OpenAi {
    OpenAi::new(base, None, timeouts, Backoff::instant()).unwrap()
}

fn fast() -> Timeouts {
    Timeouts {
        connect: Duration::from_secs(2),
        first_token: Duration::from_secs(5),
        idle: Duration::from_secs(5),
    }
}

async fn collect(mut rx: Receiver<Event>) -> Vec<Event> {
    let mut out = Vec::new();
    while let Some(e) = rx.recv().await {
        out.push(e);
    }
    out
}

fn text(s: &str) -> Event {
    Event::TextDelta { text: s.to_owned() }
}

#[tokio::test]
async fn streams_text_deltas_in_order() {
    // 7-byte pieces cut lines and Chinese characters in the middle.
    let fake = Fake::start(vec![Reply::sse_in_pieces(STREAM.as_bytes(), 7)]).await;
    let c = client(&fake.base, fast());
    let events = collect(c.chat(&Request::ask("m", "嗨"))).await;
    assert_eq!(
        events[..3],
        [
            Event::ThinkingDelta {
                text: "先想一下".to_owned()
            },
            text("你好"),
            text("，世界"),
        ]
    );
    assert_eq!(
        events.last(),
        Some(&Event::Done {
            reason: DoneReason::Stop
        })
    );
    let sent = fake.requests.lock().unwrap().join("");
    assert!(sent.contains("POST /chat/completions"));
    let body: Value = serde_json::from_str(sent.split("\r\n\r\n").nth(1).unwrap()).unwrap();
    assert_eq!(body["stream"], true);
    assert_eq!(body["stream_options"]["include_usage"], true);
    assert_eq!(body["messages"][0]["content"], "嗨");
}

/// Byte offset just after the `n`th blank-line-terminated block.
fn after_blocks(n: usize) -> usize {
    STREAM
        .match_indices("\n\n")
        .nth(n - 1)
        .map_or(STREAM.len(), |(i, _)| i + 2)
}

#[tokio::test]
async fn deltas_are_forwarded_before_the_stream_ends() {
    // Blocks: role, thinking, "你好" ... then silence.
    let mut reply = Reply::ok("text/event-stream", &STREAM.as_bytes()[..after_blocks(3)]);
    reply.stall = true;
    let fake = Fake::start(vec![reply]).await;
    let mut rx = client(&fake.base, fast()).chat(&Request::ask("m", "x"));
    let mut got = Vec::new();
    while let Ok(Some(e)) = tokio::time::timeout(Duration::from_secs(2), rx.recv()).await {
        got.push(e);
        if got.contains(&text("你好")) {
            break;
        }
    }
    assert!(got.contains(&text("你好")), "{got:?}");
}

#[tokio::test]
async fn usage_is_reported() {
    let fake = Fake::start(vec![Reply::ok("text/event-stream", STREAM.as_bytes())]).await;
    let events = collect(client(&fake.base, fast()).chat(&Request::ask("m", "x"))).await;
    let n = events.len();
    assert_eq!(
        events[n - 2],
        Event::Usage {
            input: 8,
            output: 5,
            cache_read: 4,
            cache_write: 0
        }
    );
}

#[tokio::test]
async fn tool_call_deltas_are_joined() {
    let sse = concat!(
        "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"c1\",\"function\":{\"name\":\"get_time\",\"arguments\":\"\"}}]}}]}\n\n",
        "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"function\":{\"arguments\":\"{\\\"tz\\\":\"}}]}}]}\n\n",
        "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"function\":{\"arguments\":\"\\\"UTC\\\"}\"}}]}}]}\n\n",
        "data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"tool_calls\"}]}\n\n",
        "data: [DONE]\n\n",
    );
    let fake = Fake::start(vec![Reply::ok("text/event-stream", sse.as_bytes())]).await;
    let events = collect(client(&fake.base, fast()).chat(&Request::ask("m", "x"))).await;
    assert_eq!(
        events,
        vec![
            Event::ToolArgsDelta {
                id: "c1".into(),
                name: "get_time".into(),
                delta: "{\"tz\":".into()
            },
            Event::ToolArgsDelta {
                id: "c1".into(),
                name: "get_time".into(),
                delta: "\"UTC\"}".into()
            },
            Event::ToolCall {
                id: "c1".into(),
                name: "get_time".into(),
                args_json: "{\"tz\":\"UTC\"}".into()
            },
            Event::Done {
                reason: DoneReason::ToolCalls
            }
        ]
    );
}

fn error_kind(events: &[Event]) -> Option<ErrorKind> {
    match events.last() {
        Some(Event::Error { kind, .. }) => Some(*kind),
        _ => None,
    }
}

// FR-prov-20
#[tokio::test]
async fn http_429_is_retried_then_temporary() {
    let fake = Fake::start(vec![Reply::status(
        429,
        r#"{"error":{"code":"rate_limit_exceeded"}}"#,
    )])
    .await;
    let events = collect(client(&fake.base, fast()).chat(&Request::ask("m", "x"))).await;
    assert_eq!(error_kind(&events), Some(ErrorKind::Temporary));
    assert_eq!(fake.hits(), 4, "one try and three retries");
}

#[tokio::test]
async fn temporary_error_recovers_on_retry() {
    let fake = Fake::start(vec![
        Reply::status(503, "{}"),
        Reply::ok("text/event-stream", STREAM.as_bytes()),
    ])
    .await;
    let events = collect(client(&fake.base, fast()).chat(&Request::ask("m", "x"))).await;
    assert!(events.contains(&text("你好")));
    assert_eq!(fake.hits(), 2);
}

// FR-prov-19
#[tokio::test]
async fn quota_code_is_not_retried() {
    let fake = Fake::start(vec![Reply::status(
        429,
        r#"{"error":{"code":"insufficient_quota"}}"#,
    )])
    .await;
    let events = collect(client(&fake.base, fast()).chat(&Request::ask("m", "x"))).await;
    assert_eq!(error_kind(&events), Some(ErrorKind::QuotaExceeded));
    assert_eq!(fake.hits(), 1);
}

// FR-prov-19
#[tokio::test]
async fn connection_refused_is_unreachable() {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    drop(l);
    let c = client(&base, fast());
    let events = collect(c.chat(&Request::ask("m", "x"))).await;
    assert_eq!(error_kind(&events), Some(ErrorKind::Unreachable));
    assert_eq!(
        c.list_models().await.unwrap_err().kind,
        ErrorKind::Unreachable
    );
}

// FR-prov-20, NFR-prov-5
#[tokio::test]
async fn idle_timeout_is_error() {
    let mut reply = Reply::ok("text/event-stream", &STREAM.as_bytes()[..after_blocks(3)]);
    reply.stall = true;
    let fake = Fake::start(vec![reply]).await;
    let t = Timeouts {
        idle: Duration::from_millis(200),
        ..fast()
    };
    let events = collect(client(&fake.base, t).chat(&Request::ask("m", "x"))).await;
    assert!(events.contains(&text("你好")));
    assert_eq!(error_kind(&events), Some(ErrorKind::Temporary));
    assert_eq!(fake.hits(), 1, "no retry once output was streamed");
}

#[tokio::test]
async fn list_models_parses() {
    let fake = Fake::start(vec![Reply::ok("application/json", MODELS.as_bytes())]).await;
    let ids = client(&fake.base, fast()).list_models().await.unwrap();
    assert_eq!(ids, vec!["llama3.2:3b", "qwen3:8b"]);
    assert!(fake.requests.lock().unwrap()[0].starts_with("GET /models"));
}

// FR-prov-8
#[tokio::test]
async fn a_model_that_refuses_the_thinking_level_is_asked_again_without_it() {
    let refusal = r#"{"error":{"message":"Unrecognized request argument: reasoning_effort","param":"reasoning_effort"}}"#;
    let fake = Fake::start(vec![
        Reply::status(400, refusal),
        Reply::sse_in_pieces(STREAM.as_bytes(), 64),
    ])
    .await;
    let c = client(&fake.base, fast());
    let mut req = Request::ask("plain-model", "嗨");
    req.thinking = Thinking::Deep;
    let events = collect(c.chat(&req)).await;
    assert!(
        matches!(events.last(), Some(Event::Done { .. })),
        "{events:?}"
    );
    assert_eq!(
        fake.hits(),
        2,
        "the refusal is not a retry of the same body"
    );
    {
        let sent = fake.requests.lock().unwrap();
        assert!(sent[0].contains("reasoning_effort"));
        assert!(!sent[1].contains("reasoning_effort"));
    }
    // remembered: the next question does not send it at all
    collect(c.chat(&req)).await;
    assert!(!fake.requests.lock().unwrap()[2].contains("reasoning_effort"));
    // another model of the same service is still asked with it
    let mut other = Request::ask("other-model", "嗨");
    other.thinking = Thinking::Deep;
    collect(c.chat(&other)).await;
    assert!(fake.requests.lock().unwrap()[3].contains("reasoning_effort"));
}

// xAI words it differently and puts the words straight in "error" (12-05: Grok non-reasoning + a thinking level failed)
#[tokio::test]
async fn xai_refusing_reasoning_effort_is_asked_again_without_it() {
    let refusal = r#"{"code":"invalid-argument","error":"Model grok-x does not support parameter reasoningEffort."}"#;
    let fake = Fake::start(vec![
        Reply::status(400, refusal),
        Reply::sse_in_pieces(STREAM.as_bytes(), 64),
    ])
    .await;
    let c = client(&fake.base, fast());
    let mut req = Request::ask("grok-x", "嗨");
    req.thinking = Thinking::Fast;
    let events = collect(c.chat(&req)).await;
    assert!(
        matches!(events.last(), Some(Event::Done { .. })),
        "{events:?}"
    );
    assert!(!fake.requests.lock().unwrap()[1].contains("reasoning_effort"));
}

fn refuses(param: &str) -> String {
    format!(
        r#"{{"error":{{"message":"Unsupported parameter: '{param}' is not supported with this model.","type":"invalid_request_error","param":"{param}","code":"unsupported_parameter"}}}}"#
    )
}

fn sent_body(fake: &Fake, i: usize) -> Value {
    let raw = fake.requests.lock().unwrap()[i].clone();
    serde_json::from_str(raw.split("\r\n\r\n").nth(1).unwrap_or("{}")).unwrap_or(Value::Null)
}

// #686
#[tokio::test]
async fn every_call_is_capped_with_max_tokens() {
    let fake = Fake::start(vec![Reply::sse_in_pieces(STREAM.as_bytes(), 64)]).await;
    let events = collect(client(&fake.base, fast()).chat(&Request::ask("m", "嗨"))).await;
    assert!(matches!(events.last(), Some(Event::Done { .. })));
    let body = sent_body(&fake, 0);
    assert_eq!(body["max_tokens"], OUTPUT_CAP);
    assert!(body.get("max_completion_tokens").is_none());
    // a caller's own limit wins
    let mut req = Request::ask("m", "嗨");
    req.max_tokens = Some(50);
    collect(client(&fake.base, fast()).chat(&req)).await;
    assert_eq!(sent_body(&fake, 1)["max_tokens"], 50);
}

#[tokio::test]
async fn a_service_wanting_max_completion_tokens_is_asked_again_with_it() {
    let fake = Fake::start(vec![
        Reply::status(400, &refuses("max_tokens")),
        Reply::sse_in_pieces(STREAM.as_bytes(), 64),
    ])
    .await;
    let c = client(&fake.base, fast());
    let req = Request::ask("o-model", "嗨");
    let events = collect(c.chat(&req)).await;
    assert!(
        matches!(events.last(), Some(Event::Done { .. })),
        "{events:?}"
    );
    assert_eq!(fake.hits(), 2, "the refusal is not a retry");
    assert!(sent_body(&fake, 0).get("max_tokens").is_some());
    let second = sent_body(&fake, 1);
    assert_eq!(second["max_completion_tokens"], OUTPUT_CAP);
    assert!(second.get("max_tokens").is_none());
    // remembered: the next call goes straight to what works
    collect(c.chat(&req)).await;
    let third = sent_body(&fake, 2);
    assert_eq!(third["max_completion_tokens"], OUTPUT_CAP);
    assert!(third.get("max_tokens").is_none());
}

#[tokio::test]
async fn a_service_refusing_both_gets_no_cap_and_is_remembered() {
    let fake = Fake::start(vec![
        Reply::status(400, &refuses("max_tokens")),
        Reply::status(400, &refuses("max_completion_tokens")),
        Reply::sse_in_pieces(STREAM.as_bytes(), 64),
    ])
    .await;
    let c = client(&fake.base, fast());
    let req = Request::ask("bare-model", "嗨");
    let events = collect(c.chat(&req)).await;
    assert!(
        matches!(events.last(), Some(Event::Done { .. })),
        "{events:?}"
    );
    assert_eq!(fake.hits(), 3);
    let last = sent_body(&fake, 2);
    assert!(last.get("max_tokens").is_none() && last.get("max_completion_tokens").is_none());
    collect(c.chat(&req)).await;
    let next = sent_body(&fake, 3);
    assert!(next.get("max_tokens").is_none() && next.get("max_completion_tokens").is_none());
    // another model of the same service is still tried with the cap
    collect(c.chat(&Request::ask("other", "嗨"))).await;
    assert!(sent_body(&fake, 4).get("max_tokens").is_some());
}

#[tokio::test]
async fn a_service_with_a_lower_limit_is_asked_again_with_its_number() {
    let said = r#"{"error":{"message":"max_tokens is too large: 32000. This model supports at most 16384 completion tokens.","param":"max_tokens"}}"#;
    let fake = Fake::start(vec![
        Reply::status(400, said),
        Reply::sse_in_pieces(STREAM.as_bytes(), 64),
    ])
    .await;
    let events = collect(client(&fake.base, fast()).chat(&Request::ask("small", "嗨"))).await;
    assert!(
        matches!(events.last(), Some(Event::Done { .. })),
        "{events:?}"
    );
    assert_eq!(sent_body(&fake, 1)["max_tokens"], 16384);
}

#[tokio::test]
async fn an_answer_cut_by_the_cap_ends_as_length() {
    let cut = "data: {\"choices\":[{\"delta\":{\"content\":\"前半\"},\"finish_reason\":null}]}\n\ndata: {\"choices\":[{\"delta\":{},\"finish_reason\":\"length\"}]}\n\ndata: [DONE]\n\n";
    let fake = Fake::start(vec![Reply::sse_in_pieces(cut.as_bytes(), 64)]).await;
    let events = collect(client(&fake.base, fast()).chat(&Request::ask("m", "寫"))).await;
    assert_eq!(
        events.last(),
        Some(&Event::Done {
            reason: DoneReason::Length
        })
    );
}

fn tool_history() -> Request {
    let mut r = Request::ask("m", "現在幾點");
    r.tools = vec![Tool {
        name: "now".into(),
        description: "現在時間".into(),
        parameters: serde_json::json!({ "type": "object" }),
    }];
    r.messages.push(Message {
        role: Role::Assistant,
        content: vec![
            Part::Text("我查一下".into()),
            Part::ToolUse {
                id: "c1".into(),
                name: "now".into(),
                args_json: "{}".into(),
            },
        ],
    });
    r.messages.push(Message {
        role: Role::User,
        content: vec![Part::ToolResult {
            id: "c1".into(),
            content: "12:00".into(),
            is_error: false,
        }],
    });
    r
}

#[tokio::test]
async fn tool_calls_and_results_go_back_in_openai_form() {
    let fake = Fake::start(vec![Reply::ok("text/event-stream", b"data: [DONE]\n\n")]).await;
    collect(client(&fake.base, fast()).chat(&tool_history())).await;
    let sent = fake.requests.lock().unwrap().join("");
    let body: Value = serde_json::from_str(sent.split("\r\n\r\n").nth(1).unwrap()).unwrap();
    assert_eq!(body["tools"][0]["function"]["name"], "now");
    let m = &body["messages"];
    assert_eq!(m[1]["role"], "assistant");
    assert_eq!(m[1]["content"], "我查一下");
    assert_eq!(m[1]["tool_calls"][0]["id"], "c1");
    assert_eq!(m[1]["tool_calls"][0]["function"]["arguments"], "{}");
    assert_eq!(m[2]["role"], "tool");
    assert_eq!(m[2]["tool_call_id"], "c1");
    assert_eq!(m[2]["content"], "12:00");
    assert_eq!(m.as_array().unwrap().len(), 3);
}
