//! The OpenAI adapter against the real model husky (run by `make check-all`).

use anybot_provider::husky::{Husky, Xai};
use anybot_provider::{
    Backoff, DoneReason, Event, Message, OpenAi, Part, Request, Role, Service, Thinking, Timeouts,
    Tool,
};
use serde_json::json;

fn client() -> OpenAi {
    match Husky::load()
        .map(|h| OpenAi::new(&h.url, Some(h.key), Timeouts::default(), Backoff::default()))
    {
        Ok(Ok(c)) => c,
        Ok(Err(e)) => unreachable!("client: {e:?}"),
        Err(e) => unreachable!("{e}"),
    }
}

async fn run(c: &OpenAi, req: &Request) -> Vec<Event> {
    let mut rx = c.chat(req);
    let mut out = Vec::new();
    while let Some(e) = rx.recv().await {
        out.push(e);
    }
    out
}

fn text_of(events: &[Event]) -> String {
    events
        .iter()
        .filter_map(|e| match e {
            Event::TextDelta { text } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

fn weather() -> Tool {
    Tool {
        name: "get_weather".into(),
        description: "Get the weather of a city".into(),
        parameters: json!({
            "type": "object",
            "properties": { "city": { "type": "string" } },
            "required": ["city"]
        }),
    }
}

// #686: with no limit of its own the call is capped, and a normal answer still works
#[tokio::test]
#[ignore = "real husky; run by make check-all"]
async fn real_husky_answers_normally_with_the_output_cap() {
    let req = Request::ask(Husky::MODEL, "Reply with exactly one word: pong");
    assert!(req.max_tokens.is_none(), "the cap is added by the adapter");
    let events = run(&client(), &req).await;
    assert!(
        !events.iter().any(|e| matches!(e, Event::Error { .. })),
        "{events:?}"
    );
    assert!(
        text_of(&events).to_lowercase().contains("pong"),
        "{events:?}"
    );
    assert!(
        matches!(events.last(), Some(Event::Done { .. })),
        "{events:?}"
    );
}

// FR-prov-1
#[tokio::test]
#[ignore = "real husky; run by make check-all"]
async fn real_husky_streams_text_usage_and_reasoning() {
    let mut req = Request::ask(Husky::MODEL, "Reply with exactly one word: pong");
    req.max_tokens = Some(2000);
    let events = run(&client(), &req).await;
    assert!(
        !events.iter().any(|e| matches!(e, Event::Error { .. })),
        "{events:?}"
    );
    assert!(
        text_of(&events).to_lowercase().contains("pong"),
        "{events:?}"
    );
    assert!(events.len() > 2, "text arrives in pieces: {events:?}");
    let used = events
        .iter()
        .any(|e| matches!(e, Event::Usage { input, output, .. } if *input > 0 && *output > 0));
    assert!(used, "usage counted: {events:?}");
    assert!(matches!(
        events.last(),
        Some(Event::Done {
            reason: DoneReason::Stop
        })
    ));
    // husky answers with a reasoning field; it is shown as thinking, not as text
    let thinking: String = events
        .iter()
        .filter_map(|e| match e {
            Event::ThinkingDelta { text } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert!(!thinking.is_empty(), "reasoning handled: {events:?}");
    assert!(!text_of(&events).contains(&thinking));
}

#[tokio::test]
#[ignore = "real husky; run by make check-all"]
async fn real_husky_thinking_levels_are_accepted() {
    let c = client();
    for level in [Thinking::Fast, Thinking::Balanced, Thinking::Deep] {
        let mut req = Request::ask(Husky::MODEL, "Say hi");
        req.thinking = level;
        req.max_tokens = Some(2000);
        let events = run(&c, &req).await;
        assert!(
            matches!(events.last(), Some(Event::Done { .. })),
            "{level:?}: {events:?}"
        );
    }
}

#[tokio::test]
#[ignore = "real husky; run by make check-all"]
async fn real_husky_tool_call_round_trip() {
    let c = client();
    let mut req = Request::ask(Husky::MODEL, "What is the weather in Taipei? Use the tool.");
    req.tools = vec![weather()];
    req.max_tokens = Some(2000);
    let events = run(&c, &req).await;
    let Some(Event::ToolCall {
        id,
        name,
        args_json,
    }) = events
        .iter()
        .find(|e| matches!(e, Event::ToolCall { .. }))
        .cloned()
    else {
        unreachable!("no tool call: {events:?}");
    };
    assert_eq!(name, "get_weather");
    assert!(args_json.contains("Taipei"), "{args_json}");
    assert!(matches!(
        events.last(),
        Some(Event::Done {
            reason: DoneReason::ToolCalls
        })
    ));
    // hand the result back; the model answers with it
    req.messages.push(Message {
        role: Role::Assistant,
        content: vec![Part::ToolUse {
            id: id.clone(),
            name,
            args_json,
        }],
    });
    req.messages.push(Message {
        role: Role::User,
        content: vec![Part::ToolResult {
            id,
            content: "Sunny, 31 degrees".into(),
            is_error: false,
        }],
    });
    let events = run(&c, &req).await;
    let answer = text_of(&events);
    assert!(answer.contains("31"), "{events:?}");
}

#[tokio::test]
#[ignore = "real husky; run by make check-all"]
async fn real_husky_lists_models_through_the_service() {
    let ids = Service::OpenAi(client())
        .list_models()
        .await
        .expect("models");
    for m in ["husky", "kleekai", "malamute"] {
        assert!(ids.iter().any(|i| i == m), "{m} missing from {ids:?}");
    }
}

fn grok() -> OpenAi {
    match Xai::load()
        .map(|x| OpenAi::new(&x.url, Some(x.key), Timeouts::default(), Backoff::default()))
    {
        Ok(Ok(c)) => c,
        Ok(Err(e)) => unreachable!("client: {e:?}"),
        Err(e) => unreachable!("{e}"),
    }
}

#[tokio::test]
#[ignore = "real xAI Grok (costs a little); run by make check-all"]
async fn paid_xai_chat_and_tool_call() {
    let c = grok();
    let mut req = Request::ask(Xai::MODEL, "What is the weather in Taipei? Use the tool.");
    req.tools = vec![weather()];
    req.max_tokens = Some(300);
    let events = run(&c, &req).await;
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::ToolCall { name, .. } if name == "get_weather")),
        "{events:?}"
    );
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::Usage { input, .. } if *input > 0))
    );
    let ids = Service::OpenAi(grok()).list_models().await.expect("models");
    assert!(ids.iter().any(|i| i == Xai::MODEL), "{ids:?}");
}
