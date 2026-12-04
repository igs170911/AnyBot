//! The default rules for the screen tool and how it asks (FR-scr-10, FR-scr-11, FR-scr-12):
//! the tool's own call is judged by the tool, once it has looked.

use anybot_store::NewGateRule;
use anybot_tools::test_support::{Setup, setup};
use anybot_tools::{Gate, GateCall, Verdict};
use serde_json::{Value, json};
use tokio::sync::watch;

use super::*;
use crate::judge::Judgement;
use crate::matcher::Outcome;

async fn gate(name: &str) -> (PermissionGate, Setup) {
    let s = setup(name, 1).await;
    (PermissionGate::new(s.db.clone(), "/h/u".into()), s)
}

async fn judged(g: &PermissionGate, s: &Setup, action: &str, text: &str) -> Judgement {
    let input = TryInput {
        category: "screen".into(),
        action: action.into(),
        text: text.into(),
    };
    g.try_input(s.bot, &input).await.unwrap()
}

fn call(s: &Setup, id: &str, args: Value) -> (GateCall, watch::Sender<bool>) {
    let (tx, stop) = watch::channel(false);
    let c = GateCall {
        bot_id: s.bot,
        thread_id: s.thread,
        turn_id: 1,
        step: 1,
        call_id: id.into(),
        tool: "computer".into(),
        category: Some("screen".into()),
        args,
        stop,
    };
    (c, tx)
}

// FR-scr-11
#[tokio::test]
async fn looking_is_allowed_and_operating_asks_by_default() {
    let (g, s) = gate("screen-default").await;
    assert_eq!(judged(&g, &s, "look", "calc").await.outcome, Outcome::Allow);
    assert_eq!(
        judged(&g, &s, "operate", "calc").await.outcome,
        Outcome::Ask
    );
}

// FR-scr-11
#[tokio::test]
async fn a_button_with_a_payment_word_is_asked_even_when_the_app_is_always_allowed() {
    let (g, s) = gate("screen-pay").await;
    let allow = NewGateRule {
        category: "screen".into(),
        action: "operate".into(),
        target: "shop".into(),
        machine: "*".into(),
        result: "allow".into(),
        note: String::new(),
        enabled: true,
        hook: Default::default(),
    };
    s.db.gate_add_rule(s.bot, allow).await.unwrap();
    assert_eq!(
        judged(&g, &s, "operate", "shop text:Details").await.outcome,
        Outcome::Allow
    );
    for word in ["付款", "Pay now", "Empty trash", "刪除這個", "SEND"] {
        let j = judged(&g, &s, "operate", &format!("shop text:{word}")).await;
        assert_eq!(j.outcome, Outcome::Ask, "{word}");
    }
}

// FR-scr-11
#[tokio::test]
async fn a_window_with_anybot_in_its_title_is_blocked_whatever_the_app() {
    let (g, s) = gate("screen-own").await;
    let j = judged(&g, &s, "operate", "browser title:AnyBot - 設定").await;
    assert_eq!(j.outcome, Outcome::Block);
    assert_eq!(
        judged(&g, &s, "operate", "browser title:Docs")
            .await
            .outcome,
        Outcome::Ask
    );
    // looking is not touched by the rule
    assert_eq!(
        judged(&g, &s, "look", "browser title:AnyBot").await.outcome,
        Outcome::Allow
    );
}

// FR-scr-10
#[tokio::test]
async fn the_tool_asks_with_the_program_the_title_and_the_text_and_its_own_call_is_not_judged_early()
 {
    let (g, s) = gate("screen-asks").await;
    // the model's call: judged by the tool afterwards, so nothing is asked now
    let (c, _tx) = call(&s, "c1", json!({ "action": "click", "id": 3 }));
    assert!(matches!(g.check(&c).await, Verdict::Allow(_)));
    // the tool's own question about a window of AnyBot: blocked, no card
    let args = json!({ "action": "operate", "judged": true, "app": "Browser", "title": "AnyBot - 設定", "text": "save" });
    let (c, _tx) = call(&s, "c2~scr0", args);
    assert!(matches!(g.check(&c).await, Verdict::Deny(_)));
    // looking at a calculator: allowed at once
    let args = json!({ "action": "look", "judged": true, "app": "calc", "title": "Calculator", "text": "" });
    let (c, _tx) = call(&s, "c3~scr0", args);
    assert!(matches!(g.check(&c).await, Verdict::Allow(_)));
}

// FR-scr-10
#[tokio::test]
async fn the_machine_is_part_of_what_is_judged() {
    let (g, s) = gate("screen-machine").await;
    let r = NewGateRule {
        category: "screen".into(),
        action: "operate".into(),
        target: "calc".into(),
        machine: anybot_store::machine_ref(7),
        result: "allow".into(),
        note: String::new(),
        enabled: true,
        hook: Default::default(),
    };
    s.db.gate_add_rule(s.bot, r).await.unwrap();
    let args = |machine: &str| json!({ "action": "operate", "judged": true, "app": "calc", "text": "", "machine": machine });
    let (c, _tx) = call(&s, "c0~scr0", args(&anybot_store::machine_ref(7)));
    assert!(matches!(g.check(&c).await, Verdict::Allow(_)));
    let (c, _tx) = call(&s, "c1~scr0", args(&anybot_store::machine_ref(8)));
    // a rule for machine 7 does not cover another machine: the call waits for a card, so it has not returned
    let g2 = g.clone();
    let waiting = tokio::spawn(async move { g2.check(&c).await });
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    assert!(!waiting.is_finished());
    waiting.abort();
}
