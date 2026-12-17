//! A step AnyBot itself blocks (nobody was asked) is told to the person in
//! the chat, once for each reason; a refusal the person gave is not.

use std::sync::Arc;

use serde_json::json;

use anybot_tools::{BoxFuture, Gate, GateCall, Verdict};

use crate::test_support::lp::lp;
use crate::test_support::scripted::{Ask, Reply};

/// Denies everything; `blocks` says whether AnyBot did it without asking.
struct Denies {
    blocks: bool,
}

impl Gate for Denies {
    fn check<'a>(&'a self, _c: &'a GateCall) -> BoxFuture<'a, Verdict> {
        Box::pin(async { Verdict::Deny("no".into()) })
    }
    fn block_why<'a>(&'a self, c: &'a GateCall) -> BoxFuture<'a, Option<&'static str>> {
        let why = match (self.blocks, c.tool.as_str()) {
            (false, _) => None,
            (true, "shell") => Some("rule"),
            (true, _) => Some("own_data"),
        };
        Box::pin(async move { why })
    }
}

async fn notices(blocks: bool, asks: Vec<Ask>) -> Vec<String> {
    let name = if blocks {
        "host-blocked"
    } else {
        "host-refused"
    };
    let l = lp(name, vec![], Some(Arc::new(Denies { blocks })), move |_| {
        Reply::text("agent done").asking(asks.clone())
    })
    .await;
    l.say("c1", "go").await;
    l.wait("turn.ended", 1).await;
    l.bodies("chat.notice")
        .await
        .iter()
        .filter_map(|b| b["text"].as_str().map(str::to_owned))
        .collect()
}

#[tokio::test]
async fn a_step_anybot_blocked_is_told_once_per_reason() {
    let a = || Ask::Permission("edit_file", json!({ "path": "/data/anybot.db" }));
    let told = notices(
        true,
        vec![
            a(),
            a(),
            Ask::Permission("shell", json!({ "command": "ls" })),
        ],
    )
    .await;
    assert_eq!(told.len(), 2, "{told:?}");
    assert!(told[0].contains("agent_step_blocked") && told[0].contains("agent_block_own_data"));
    assert!(told[0].contains("title of edit_file"), "{}", told[0]);
    assert!(told[1].contains("agent_block_rule"), "{}", told[1]);
}

#[tokio::test]
async fn a_refusal_the_person_gave_is_not_told_as_a_block() {
    let told = notices(
        false,
        vec![Ask::Permission("shell", json!({ "command": "ls" }))],
    )
    .await;
    assert!(told.is_empty(), "{told:?}");
}
