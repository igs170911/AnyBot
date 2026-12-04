//! The rules of the moments 「message」 and 「after」.

use serde_json::json;

use crate::test_support::lp::lp;
use crate::test_support::scripted::{Probe, Reply, all_text, results_in};
use anybot_provider::{Part, Role};
use anybot_store::{Hook, NewGateRule};
use anybot_tools::ToolOutput;

fn rule(phase: &str, cond: &str, target: &str, how: &str, replace: &str) -> NewGateRule {
    NewGateRule {
        category: "text".into(),
        action: cond.into(),
        target: target.into(),
        machine: "*".into(),
        result: "allow".into(),
        note: String::new(),
        enabled: true,
        hook: Hook {
            phase: phase.into(),
            how: how.into(),
            replace: replace.into(),
            ..Hook::default()
        },
    }
}

// FR-rule-2
#[tokio::test]
async fn a_rule_of_the_message_moment_changes_what_the_bot_reads_not_the_chat() {
    let l = lp("rules-message", Vec::new(), None, |r| {
        Reply::text(&format!("read: {}", all_text(r, Role::User)))
    })
    .await;
    l.db.gate_add_rule(l.bot, rule("message", "contains", "foo", "fix", "bar"))
        .await
        .unwrap();
    l.say("m1", "say foo please").await;
    l.wait("turn.ended", 1).await;
    let done = l.bodies("text.done").await.pop().unwrap();
    assert!(
        done["text"].as_str().unwrap().contains("say bar please"),
        "{done}"
    );
    let said = l.bodies("chat.user").await.pop().unwrap();
    assert_eq!(
        said["text"], "say foo please",
        "the chat keeps the user's own words"
    );
    let hits = l.bodies("rule.hit").await;
    assert!(
        hits.iter()
            .any(|h| h["phase"] == "message" && h["how"] == "fix")
    );
}

// FR-rule-2
#[tokio::test]
async fn a_rule_of_the_after_moment_changes_a_tool_result_before_the_bot_reads_it() {
    let tool = Probe::new("look", |_| ToolOutput::ok("the code is 4711"));
    let l = lp("rules-after", vec![tool], None, |r| {
        if results_in(r) == 0 {
            Reply::calls(&[("c1", "look", json!({}))])
        } else {
            Reply::text("ok")
        }
    })
    .await;
    l.db.gate_add_rule(l.bot, rule("after", "pattern", r"\d{4}", "fix", "####"))
        .await
        .unwrap();
    l.say("m1", "go").await;
    l.wait("turn.ended", 1).await;
    let steps = l.gw.steps();
    let last = steps[1].messages.last().unwrap();
    let Part::ToolResult { content, .. } = &last.content[0] else {
        panic!("no result");
    };
    assert_eq!(content, "the code is ####");
    let finished = l.bodies("tool.finished").await.pop().unwrap();
    assert_eq!(
        finished["text"], "the code is ####",
        "what is kept is what the Bot read"
    );
}
