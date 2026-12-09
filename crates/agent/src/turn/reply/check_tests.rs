//! The check of a finished answer: sent back, asked about, marked (FR-rule-3, FR-rule-4).

use crate::test_support::lp::lp;
use crate::test_support::scripted::Reply;
use anybot_provider::Role;
use anybot_store::{Hook, NewGateRule};
use serde_json::json;

use crate::test_support::scripted::{all_text, results_in};

fn rule(cond: &str, target: &str, how: &str, note: &str) -> NewGateRule {
    NewGateRule {
        category: "text".into(),
        action: cond.into(),
        target: target.into(),
        machine: "*".into(),
        result: "allow".into(),
        note: note.into(),
        enabled: true,
        hook: Hook {
            phase: "reply".into(),
            how: how.into(),
            ..Hook::default()
        },
    }
}

async fn has_note(l: &crate::test_support::lp::L, code: &str) -> bool {
    l.bodies("turn.note")
        .await
        .iter()
        .any(|b| b["text"].as_str().is_some_and(|t| t.contains(code)))
}

// FR-rule-4
#[tokio::test]
async fn an_answer_that_breaks_a_rule_is_sent_back_and_the_draft_is_never_shown() {
    let l = lp("reply-retry", Vec::new(), None, |r| {
        if all_text(r, Role::User).contains("【規則】") {
            Reply::text("fine")
        } else {
            Reply::text("this is BAD")
        }
    })
    .await;
    l.db.gate_add_rule(l.bot, rule("contains", "BAD", "retry", "no bad words"))
        .await
        .unwrap();
    l.say("m1", "hi").await;
    l.wait("turn.ended", 1).await;
    let done = l.bodies("text.done").await.pop().unwrap();
    assert_eq!(done["text"], "fine");
    let deltas = l.db.turn_deltas(l.thread, 1, u64::MAX).await.unwrap();
    let shown: String = deltas
        .iter()
        .map(|e| {
            let b: serde_json::Value = serde_json::from_str(&e.data.body).unwrap();
            b["text"].as_str().unwrap().to_owned()
        })
        .collect();
    assert_eq!(shown, "fine", "the draft was held, not streamed");
    assert_eq!(l.gw.steps().len(), 2);
    assert!(l.gw.steps()[1].messages.iter().any(|m| {
        m.role == Role::User
            && m.content
                .iter()
                .any(|p| matches!(p, anybot_provider::Part::Text(t) if t.contains("no bad words")))
    }));
    assert!(!has_note(&l, "rule_failed").await);
}

// FR-rule-4
#[tokio::test]
async fn it_is_sent_back_twice_at_most_then_shown_as_it_is_and_marked() {
    let l = lp("reply-retry-max", Vec::new(), None, |_| {
        Reply::text("BAD again")
    })
    .await;
    l.db.gate_add_rule(l.bot, rule("contains", "BAD", "retry", ""))
        .await
        .unwrap();
    l.say("m1", "hi").await;
    l.wait("turn.ended", 1).await;
    assert_eq!(l.gw.steps().len(), 3, "the first answer and two more");
    let done = l.bodies("text.done").await.pop().unwrap();
    assert_eq!(done["text"], "BAD again");
    assert!(has_note(&l, "rule_failed").await);
}

// FR-rule-4
#[tokio::test]
async fn a_rule_that_only_marks_leaves_the_answer_and_adds_a_note() {
    let l = lp("reply-flag", Vec::new(), None, |_| {
        Reply::text("a long answer")
    })
    .await;
    l.db.gate_add_rule(l.bot, rule("length", "3", "flag", "short answers only"))
        .await
        .unwrap();
    l.say("m1", "hi").await;
    l.wait("turn.ended", 1).await;
    assert_eq!(
        l.bodies("text.done").await.pop().unwrap()["text"],
        "a long answer"
    );
    assert!(has_note(&l, "rule_flag").await);
    let rules = l.db.gate_text_rules(l.bot).await.unwrap();
    assert!(rules.iter().any(|r| r.target == "3" && r.hits == 1));
}

// FR-rule-4
#[tokio::test]
async fn a_rule_that_asks_shows_a_card_and_the_answer_decides() {
    let l = lp("reply-ask", Vec::new(), None, |r| {
        if results_in(r) == 0 && all_text(r, Role::User).contains("改") {
            Reply::text("rewritten")
        } else {
            Reply::text("has emoji 😀")
        }
    })
    .await;
    l.db.gate_add_rule(l.bot, rule("emoji", "*", "ask", "no emoji"))
        .await
        .unwrap();
    l.say("m1", "hi").await;
    l.wait("loop.paused", 1).await;
    let card = l.bodies("loop.paused").await.pop().unwrap();
    assert_eq!(card["kind"], "ask");
    assert_eq!(card["choices"].as_array().unwrap().len(), 2);
    assert!(
        l.agent
            .inner
            .tools
            .questions()
            .answer(l.thread, "請改成沒有表情符號".into()),
        "the user's own words rewrite it"
    );
    l.wait("turn.ended", 1).await;
    assert_eq!(
        l.bodies("text.done").await.pop().unwrap()["text"],
        "rewritten"
    );
}

// FR-rule-3
#[tokio::test]
async fn the_model_is_asked_as_a_last_resort() {
    let l = lp("reply-model", Vec::new(), None, |r| {
        if all_text(r, Role::System).contains("YES") {
            // the check: it only finds fault with the rude one
            let rude = all_text(r, Role::User).contains("rude words");
            return Reply::text(if rude { "YES" } else { "NO" });
        }
        if all_text(r, Role::User).contains("【規則】") {
            Reply::text("polite words")
        } else {
            Reply::text("rude words")
        }
    })
    .await;
    l.db.gate_add_rule(l.bot, rule("model", "sounds rude", "retry", "polite only"))
        .await
        .unwrap();
    l.say("m1", "hi").await;
    l.wait("turn.ended", 1).await;
    assert_eq!(
        l.bodies("text.done").await.pop().unwrap()["text"],
        "polite words"
    );
}

// FR-rule-18
#[tokio::test]
async fn an_answer_after_a_change_nobody_checked_is_sent_back_once_with_the_verify_hint() {
    use crate::test_support::scripted::Probe;
    let tools: Vec<std::sync::Arc<dyn anybot_tools::Tool>> = vec![Probe::ok("edit_file")];
    let l = lp("reply-unverified", tools, None, |r| {
        if all_text(r, Role::User).contains("回頭確認") {
            return Reply::text("做好了\n沒驗證：沒讀回來");
        }
        match results_in(r) {
            0 => Reply::calls(&[("c1", "edit_file", json!({}))]),
            _ => Reply::text("做好了"),
        }
    })
    .await;
    l.say("m1", "改一下").await;
    l.wait("turn.ended", 1).await;
    let hints = l.bodies("loop.hint").await;
    assert_eq!(hints.len(), 1);
    assert!(hints[0]["text"].as_str().unwrap().contains("回頭確認"));
    let done = l.bodies("text.done").await.pop().unwrap();
    assert!(done["text"].as_str().unwrap().contains("沒驗證："));
    let rules = l.db.gate_text_rules(l.bot).await.unwrap();
    assert!(rules.iter().any(|r| r.note == "@unverified" && r.hits == 1));
}

// FR-rule-18
#[tokio::test]
async fn a_click_with_no_look_is_sent_back_and_a_screenshot_after_it_is_not() {
    use crate::test_support::scripted::Probe;
    let l = lp(
        "reply-click",
        vec![Probe::ok("computer")],
        None,
        |r| match results_in(r) {
            0 => Reply::calls(&[("c1", "computer", json!({"action": "click"}))]),
            _ => Reply::text("好了"),
        },
    )
    .await;
    l.say("m1", "按一下").await;
    l.wait("turn.ended", 1).await;
    assert!(!l.bodies("loop.hint").await.is_empty());
    // the same turn with a screenshot after the click goes out as it is
    let l2 = lp(
        "reply-click-looked",
        vec![Probe::ok("computer")],
        None,
        |r| match results_in(r) {
            0 => Reply::calls(&[("c1", "computer", json!({"action": "click"}))]),
            1 => Reply::calls(&[("c2", "computer", json!({"action": "screenshot"}))]),
            _ => Reply::text("好了"),
        },
    )
    .await;
    l2.say("m1", "按一下").await;
    l2.wait("turn.ended", 1).await;
    assert!(l2.bodies("loop.hint").await.is_empty());
    assert!(!has_note(&l2, "rule_unverified").await);
}
