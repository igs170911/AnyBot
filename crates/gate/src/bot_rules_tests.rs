//! The rules about asking another Bot for help (wiki 106 FR-ask-4).

use anybot_store::NewGateRule;
use anybot_tools::test_support::setup;
use serde_json::json;
use tokio::sync::watch;

use super::*;

fn ask(bot: i64, thread: i64, who: &str) -> GateCall {
    GateCall {
        bot_id: bot,
        thread_id: thread,
        turn_id: 1,
        step: 1,
        call_id: "c1".into(),
        tool: "ask_bot".into(),
        category: None,
        args: json!({ "bot": who, "question": "幫我" }),
        stop: watch::channel(false).1,
    }
}

fn rule(target: &str, result: &str) -> NewGateRule {
    NewGateRule {
        category: "bot".into(),
        action: "ask".into(),
        target: target.into(),
        machine: "*".into(),
        result: result.into(),
        note: String::new(),
        enabled: true,
        hook: Default::default(),
    }
}

// FR-ask-4
#[tokio::test]
async fn asking_a_bot_is_allowed_unless_a_rule_says_otherwise() {
    let s = setup("gate-ask-bot", 1).await;
    let g = PermissionGate::new(s.db.clone(), "/h/u".into());
    assert!(
        g.would_allow(&ask(s.bot, s.thread, "寫作")).await,
        "by default"
    );
    s.db.gate_add_rule(s.bot, rule("寄信", "block"))
        .await
        .unwrap();
    // the name is compared ignoring case, as Bot names are unique that way
    s.db.gate_add_rule(s.bot, rule("Mailer", "block"))
        .await
        .unwrap();
    assert!(g.would_block(&ask(s.bot, s.thread, "寄信")).await);
    assert!(g.would_block(&ask(s.bot, s.thread, "mailer")).await);
    assert!(!g.would_block(&ask(s.bot, s.thread, "寫作")).await);
    let c = ask(s.bot, s.thread, "寄信");
    let Verdict::Deny(_) = g.check(&c).await else {
        unreachable!("a blocked Bot cannot be asked");
    };
    // a rule that asks is not a block: the Bot is still listed for the model
    s.db.gate_add_rule(s.bot, rule("研究", "ask"))
        .await
        .unwrap();
    assert!(!g.would_block(&ask(s.bot, s.thread, "研究")).await);
    assert!(!g.would_allow(&ask(s.bot, s.thread, "研究")).await);
}

// FR-ask-4
#[tokio::test]
async fn a_rule_that_blocks_every_bot_hides_the_tool() {
    let s = setup("gate-ask-hide", 1).await;
    let g = PermissionGate::new(s.db.clone(), "/h/u".into());
    g.refresh(s.bot).await;
    assert!(!g.hides(s.bot, "ask_bot"));
    s.db.gate_add_rule(s.bot, rule("*", "block")).await.unwrap();
    g.refresh(s.bot).await;
    assert!(g.hides(s.bot, "ask_bot"));
}
