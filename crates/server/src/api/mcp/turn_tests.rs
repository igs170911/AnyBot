//! A turn against an MCP server: the model calls a tool of it and the result reaches the model.

use std::pin::Pin;
use std::time::Duration;

use anybot_agent::{Agent, Gateway, SendMode};
use anybot_provider::{DoneReason, Event, Part, ProviderError, Request};
use serde_json::json;
use tokio::sync::mpsc;

use super::tests::{bot, fake, login};

/// A model that calls `mcp__fake__echo`, then says what came back.
struct EchoModel;

impl Gateway for EchoModel {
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
        let result = req
            .messages
            .iter()
            .flat_map(|m| &m.content)
            .find_map(|p| match p {
                Part::ToolResult { content, .. } => Some(content.clone()),
                _ => None,
            });
        let events = match (req.max_tokens, result) {
            (Some(_), _) => vec![
                Event::TextDelta {
                    text: "title".into(),
                },
                Event::Done {
                    reason: DoneReason::Stop,
                },
            ],
            (None, None) => vec![
                Event::ToolCall {
                    id: "c1".into(),
                    name: "mcp__fake__echo".into(),
                    args_json: json!({"text": "from the model"}).to_string(),
                },
                Event::Done {
                    reason: DoneReason::ToolCalls,
                },
            ],
            (None, Some(text)) => vec![
                Event::TextDelta {
                    text: format!("the tool said: {text}"),
                },
                Event::Done {
                    reason: DoneReason::Stop,
                },
            ],
        };
        Box::pin(async move {
            let (tx, rx) = mpsc::channel(16);
            tokio::spawn(async move {
                for e in events {
                    let _ = tx.send(e).await;
                }
            });
            Ok(rx)
        })
    }
}

// a turn: the model calls an MCP tool, it runs without a card (it only reads), and the result reaches the model
#[tokio::test]
async fn a_turn_calls_an_mcp_tool_and_the_result_reaches_the_model() {
    let (mut c, state) = login("mcp-turn").await;
    let b = bot(&mut c, "A").await;
    let body = json!({"name": "fake", "transport": "stdio", "command": fake(), "bots": [b]});
    assert_eq!(c.post("/api/mcp", body).await.json["name"], "fake");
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
    let thread = state.db().thread_for_bot(b).await.unwrap().unwrap().id;
    let agent = Agent::with_toolbox(
        state.db().clone(),
        std::sync::Arc::new(EchoModel),
        state.agent().toolbox().clone(),
    );
    agent
        .send(thread, "c1".into(), "say it".into(), SendMode::Queue)
        .await
        .unwrap();
    for _ in 0..300 {
        let events = state.db().thread_history(thread).await.unwrap();
        if events.iter().any(|e| e.data.kind == "turn.ended") {
            let asked = events.iter().any(|e| e.data.kind == "gate.asked");
            let steps: Vec<String> = events
                .iter()
                .filter(|e| e.data.kind == "tool.finished")
                .map(|e| e.data.body.clone())
                .collect();
            let said = events
                .iter()
                .map(|e| e.data.body.clone())
                .collect::<Vec<_>>()
                .join("\n");
            assert!(!asked, "a read-only tool needs no card");
            assert!(
                steps.iter().any(|s| s.contains("echo: from the model")),
                "{steps:?}"
            );
            assert!(
                said.contains("the tool said: echo: from the model"),
                "{said}"
            );
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("the turn never ended");
}
