//! Tests of the Anthropic adapter against a scripted fake server.

use std::time::Duration;

use serde_json::Value;
use tokio::sync::mpsc::Receiver;

use crate::test_support::{Fake, Reply};
use crate::*;

const STREAM: &str = include_str!("../../tests/fixtures/anthropic_stream.sse");
const MODELS: &str = include_str!("../../tests/fixtures/anthropic_models.json");

fn client(base: &str, key: Option<&str>) -> Anthropic {
    let t = Timeouts {
        connect: Duration::from_secs(2),
        first_token: Duration::from_secs(5),
        idle: Duration::from_secs(5),
    };
    Anthropic::new(base, key.map(str::to_owned), t, Backoff::instant()).unwrap()
}

async fn collect(mut rx: Receiver<Event>) -> Vec<Event> {
    let mut out = Vec::new();
    while let Some(e) = rx.recv().await {
        out.push(e);
    }
    out
}

fn sent_body(fake: &Fake) -> Value {
    let sent = fake.requests.lock().unwrap().join("");
    serde_json::from_str(sent.split("\r\n\r\n").nth(1).unwrap()).unwrap()
}

#[tokio::test]
async fn anthropic_streams_text_and_thinking() {
    // 7-byte pieces cut lines and Chinese characters in the middle.
    let fake = Fake::start(vec![Reply::sse_in_pieces(STREAM.as_bytes(), 7)]).await;
    let c = client(&fake.base, Some("k-test"));
    let events = collect(c.chat(&Request::ask("claude-test", "嗨"))).await;
    assert_eq!(
        events[..4],
        [
            Event::ThinkingDelta {
                text: "先想一下".to_owned()
            },
            Event::ThinkingSignature {
                signature: "EqQB".to_owned()
            },
            Event::TextDelta {
                text: "你好".to_owned()
            },
            Event::TextDelta {
                text: "，世界".to_owned()
            },
        ]
    );
    assert!(matches!(events[4], Event::ToolArgsDelta { .. }));
    assert!(matches!(events[5], Event::ToolArgsDelta { .. }));
    assert_eq!(
        events[6],
        Event::ToolCall {
            id: "toolu_01".into(),
            name: "get_time".into(),
            args_json: "{\"tz\":\"UTC\"}".into()
        }
    );
    assert_eq!(
        events.last(),
        Some(&Event::Done {
            reason: DoneReason::ToolCalls
        })
    );
    let raw = fake.requests.lock().unwrap().join("").to_lowercase();
    assert!(raw.contains("post /v1/messages"));
    assert!(raw.contains("x-api-key: k-test"));
    assert!(raw.contains("anthropic-version: 2023-06-01"));
    let body = sent_body(&fake);
    assert_eq!(body["stream"], true);
    assert_eq!(body["messages"][0]["content"][0]["text"], "嗨");
    assert!(body.get("thinking").is_none());
}

#[tokio::test]
async fn anthropic_usage_is_reported() {
    let fake = Fake::start(vec![Reply::ok("text/event-stream", STREAM.as_bytes())]).await;
    let events = collect(client(&fake.base, None).chat(&Request::ask("m", "x"))).await;
    let n = events.len();
    assert_eq!(
        events[n - 2],
        Event::Usage {
            input: 25,
            output: 15,
            cache_read: 4,
            cache_write: 6
        }
    );
}

// #686: no caller limit means the shared cap, above every thinking budget
#[tokio::test]
async fn anthropic_without_a_limit_gets_the_output_cap_above_the_thinking_budget() {
    let body = sent(&Request::ask("claude-sonnet-4-5", "x")).await;
    assert_eq!(body["max_tokens"], OUTPUT_CAP);
    let body = sent(&Request::ask("claude-3-haiku-20240307", "x")).await;
    assert_eq!(body["max_tokens"], 4096);
    for model in ["claude-haiku-4-5-20251001", "claude-opus-4-7"] {
        let mut req = Request::ask(model, "x");
        req.thinking = Thinking::Deep;
        let body = sent(&req).await;
        let max = body["max_tokens"].as_u64().unwrap();
        assert_eq!(max, u64::from(OUTPUT_CAP));
        if let Some(b) = body["thinking"]["budget_tokens"].as_u64() {
            assert!(max > b);
        }
    }
}

// FR-prov-8
#[tokio::test]
async fn anthropic_old_models_get_a_thinking_budget() {
    for (level, budget) in [(Thinking::Balanced, 4096u32), (Thinking::Deep, 16384u32)] {
        let mut req = Request::ask("claude-haiku-4-5-20251001", "x");
        req.thinking = level;
        req.max_tokens = Some(1000);
        let body = sent(&req).await;
        assert_eq!(body["thinking"]["budget_tokens"], budget);
        assert!(body["max_tokens"].as_u64().unwrap() > u64::from(budget));
        assert!(body.get("output_config").is_none());
    }
    let mut req = Request::ask("claude-3-5-sonnet-20241022", "x");
    req.thinking = Thinking::Fast;
    let body = sent(&req).await;
    assert!(body.get("thinking").is_none() && body.get("output_config").is_none());
}

// FR-prov-8
/// Opus 4.7+, Sonnet 5.5 and the like answer 400 to `budget_tokens`.
#[tokio::test]
async fn anthropic_new_models_get_adaptive_thinking_and_effort() {
    for model in [
        "claude-opus-4-7",
        "claude-sonnet-5-5",
        "claude-opus-4-6",
        "claude-fable-5",
    ] {
        for (level, effort, thinks) in [
            (Thinking::Fast, "low", false),
            (Thinking::Balanced, "medium", true),
            (Thinking::Deep, "high", true),
        ] {
            let mut req = Request::ask(model, "x");
            req.thinking = level;
            let body = sent(&req).await;
            assert_eq!(body["output_config"]["effort"], effort, "{model}");
            assert!(body["thinking"].get("budget_tokens").is_none(), "{model}");
            assert_eq!(body["thinking"]["type"] == "adaptive", thinks, "{model}");
        }
        let body = sent(&Request::ask(model, "x")).await;
        assert!(body.get("thinking").is_none() && body.get("output_config").is_none());
    }
}

#[tokio::test]
async fn anthropic_error_shows_what_the_service_said() {
    let said = r#"{"type":"error","error":{"type":"invalid_request_error","message":"thinking.type.enabled is not supported"}}"#;
    let fake = Fake::start(vec![Reply::status(400, said)]).await;
    let events = collect(client(&fake.base, None).chat(&Request::ask("m", "x"))).await;
    let msg = events.iter().find_map(|e| match e {
        Event::Error { message, .. } => Some(message.clone()),
        _ => None,
    });
    assert_eq!(
        msg.as_deref().map(anybot_core::flat).as_deref(),
        Some(
            "provider_said(said=thinking.type.enabled is not supported, what=kind_http(kind=kind_other, status=400))"
        )
    );
}

async fn sent(req: &Request) -> Value {
    let fake = Fake::start(vec![Reply::ok("text/event-stream", STREAM.as_bytes())]).await;
    collect(client(&fake.base, None).chat(req)).await;
    sent_body(&fake)
}

fn error_kind(events: &[Event]) -> Option<ErrorKind> {
    match events.last() {
        Some(Event::Error { kind, .. }) => Some(*kind),
        _ => None,
    }
}

#[tokio::test]
async fn anthropic_529_is_temporary() {
    let fake = Fake::start(vec![Reply::status(
        529,
        r#"{"type":"error","error":{"type":"overloaded_error","message":"Overloaded"}}"#,
    )])
    .await;
    let events = collect(client(&fake.base, None).chat(&Request::ask("m", "x"))).await;
    assert_eq!(error_kind(&events), Some(ErrorKind::Temporary));
    assert_eq!(fake.hits(), 4, "one try and three retries");
}

#[tokio::test]
async fn anthropic_401_is_auth_invalid() {
    let fake = Fake::start(vec![Reply::status(
        401,
        r#"{"type":"error","error":{"type":"authentication_error","message":"invalid x-api-key"}}"#,
    )])
    .await;
    let events = collect(client(&fake.base, Some("bad")).chat(&Request::ask("m", "x"))).await;
    assert_eq!(error_kind(&events), Some(ErrorKind::AuthInvalid));
    assert_eq!(fake.hits(), 1);
    assert_eq!(
        client(&fake.base, Some("bad"))
            .list_models()
            .await
            .unwrap_err()
            .kind,
        ErrorKind::AuthInvalid
    );
}

#[tokio::test]
async fn anthropic_billing_error_is_quota() {
    let fake = Fake::start(vec![Reply::status(
        400,
        r#"{"type":"error","error":{"type":"billing_error","message":"x"}}"#,
    )])
    .await;
    let events = collect(client(&fake.base, None).chat(&Request::ask("m", "x"))).await;
    assert_eq!(error_kind(&events), Some(ErrorKind::QuotaExceeded));
}

// The service's own words for it, as its docs give them (platform.claude.com, "Context window overflow behavior").
#[tokio::test]
async fn anthropic_400_prompt_is_too_long_is_context_too_long() {
    let kind_of = |said: &'static str| async move {
        let fake = Fake::start(vec![Reply::status(400, said)]).await;
        error_kind(&collect(client(&fake.base, None).chat(&Request::ask("m", "x"))).await)
    };
    assert_eq!(
        kind_of(r#"{"type":"error","error":{"type":"invalid_request_error","message":"prompt is too long: 208310 tokens > 200000 maximum"}}"#).await,
        Some(ErrorKind::ContextTooLong)
    );
    assert_eq!(
        kind_of(r#"{"type":"error","error":{"type":"invalid_request_error","message":"messages: text content blocks must be non-empty"}}"#).await,
        Some(ErrorKind::Other)
    );
}

#[tokio::test]
async fn anthropic_error_event_in_stream() {
    let sse = "event: error\ndata: {\"type\":\"error\",\"error\":{\"type\":\"overloaded_error\",\"message\":\"x\"}}\n\n";
    let fake = Fake::start(vec![Reply::ok("text/event-stream", sse.as_bytes())]).await;
    let events = collect(client(&fake.base, None).chat(&Request::ask("m", "x"))).await;
    assert_eq!(error_kind(&events), Some(ErrorKind::Temporary));
}

#[tokio::test]
async fn anthropic_list_models() {
    let fake = Fake::start(vec![Reply::ok("application/json", MODELS.as_bytes())]).await;
    let ids = client(&fake.base, Some("k")).list_models().await.unwrap();
    assert_eq!(ids, vec!["claude-haiku-test", "claude-sonnet-test"]);
    let raw = fake.requests.lock().unwrap()[0].to_lowercase();
    assert!(raw.starts_with("get /v1/models"));
    assert!(raw.contains("x-api-key: k"));
}

#[tokio::test]
async fn anthropic_tool_blocks_and_thinking_go_back() {
    let mut req = Request::ask("claude-test", "現在幾點");
    req.tools = vec![Tool {
        name: "now".into(),
        description: "現在時間".into(),
        parameters: serde_json::json!({ "type": "object" }),
    }];
    req.messages.push(Message {
        role: Role::Assistant,
        content: vec![
            Part::Thinking {
                text: "想".into(),
                signature: "sig".into(),
            },
            Part::Thinking {
                text: "沒簽名的不送".into(),
                signature: String::new(),
            },
            Part::ToolUse {
                id: "t1".into(),
                name: "now".into(),
                args_json: "{\"a\":1}".into(),
            },
        ],
    });
    req.messages.push(Message {
        role: Role::User,
        content: vec![
            Part::Text("補充".into()),
            Part::ToolResult {
                id: "t1".into(),
                content: "12:00".into(),
                is_error: true,
            },
        ],
    });
    let body = sent(&req).await;
    let a = &body["messages"][1]["content"];
    assert_eq!(a[0]["type"], "thinking");
    assert_eq!(a[0]["signature"], "sig");
    assert_eq!(a[1]["type"], "tool_use");
    assert_eq!(a[1]["input"]["a"], 1);
    assert_eq!(a.as_array().unwrap().len(), 2);
    let u = &body["messages"][2]["content"];
    // results come first
    assert_eq!(u[0]["type"], "tool_result");
    assert_eq!(u[0]["tool_use_id"], "t1");
    assert_eq!(u[0]["is_error"], true);
    assert_eq!(u[1]["type"], "text");
}

#[tokio::test]
async fn anthropic_streams_thinking_signature() {
    let sse = concat!(
        "data: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"thinking\"}}\n\n",
        "data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"thinking_delta\",\"thinking\":\"想\"}}\n\n",
        "data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"signature_delta\",\"signature\":\"abc\"}}\n\n",
        "data: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"end_turn\"}}\n\n",
        "data: {\"type\":\"message_stop\"}\n\n",
    );
    let fake = Fake::start(vec![Reply::ok("text/event-stream", sse.as_bytes())]).await;
    let events = collect(client(&fake.base, None).chat(&Request::ask("claude-test", "x"))).await;
    assert!(events.contains(&Event::ThinkingSignature {
        signature: "abc".into()
    }));
}

// INV-provider-4
#[test]
fn a_chat_with_opencode_goes_out_with_its_conversation() {
    let mut req = Request::ask("claude-haiku-5-5", "嗨");
    req.session = Some("2".into());
    let c = client("https://opencode.ai/inference/go/anthropic", None);
    let of_chat = c.in_conversation(&req, &Value::Null);
    let rb = of_chat.with_headers(of_chat.http.post("https://opencode.ai/"));
    assert_eq!(
        rb.build().unwrap().headers()["x-opencode-session"],
        "anybot-s-2"
    );
}
