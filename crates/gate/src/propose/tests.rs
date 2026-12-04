//! Tests of `propose_rule`.

use anybot_tools::Tool;
use anybot_tools::test_support::setup;
use serde_json::json;

use super::ProposeRule;

// FR-rule-8
#[tokio::test]
async fn a_proposal_is_a_candidate_the_bot_cannot_switch_on() {
    let s = setup("propose-rule", 0).await;
    let (ctx, _stop) = s.ctx("c1");
    let out = ProposeRule
        .run(
            json!({
                "when": "emoji", "value": "*", "do": "fix", "why": "他說不要 emoji",
                "example": "好的 😀", "note": "不用 emoji",
            }),
            ctx,
        )
        .await;
    assert!(!out.is_error, "{}", out.text);
    let d = out.detail.unwrap();
    assert_eq!(d["kind"], "rule_propose");
    let id = d["rule_id"].as_i64().unwrap();
    let all = s.db.gate_all_rules(s.bot).await.unwrap();
    let r = all.iter().find(|r| r.id == id).unwrap();
    assert_eq!(r.hook.status, "candidate");
    assert_eq!(
        r.hook.cases,
        ["好的 😀"],
        "the wrong answer is its test case"
    );
    assert!(
        !s.db
            .gate_text_rules(s.bot)
            .await
            .unwrap()
            .iter()
            .any(|t| t.id == id)
    );
    // the same proposal again only adds to it
    let (ctx, _stop) = s.ctx("c2");
    let again = ProposeRule
        .run(
            json!({ "when": "emoji", "value": "*", "do": "fix", "example": "ok 😀" }),
            ctx,
        )
        .await;
    assert!(again.text.contains("補進去"), "{}", again.text);
}

// FR-rule-8
#[tokio::test]
async fn a_rule_that_makes_no_sense_is_refused_and_one_in_force_is_left_alone() {
    let s = setup("propose-bad", 0).await;
    let (ctx, _stop) = s.ctx("c1");
    let bad = ProposeRule
        .run(json!({ "when": "length", "value": "9", "do": "fix" }), ctx)
        .await;
    assert!(bad.is_error, "fix is not for length");
    let (ctx, _stop) = s.ctx("c2");
    let missing = ProposeRule.run(json!({ "when": "emoji" }), ctx).await;
    assert!(missing.is_error);
    // the built-in rule is in force already
    let (ctx, _stop) = s.ctx("c3");
    let dup = ProposeRule
        .run(
            json!({ "when": "simplified", "value": "*", "do": "fix" }),
            ctx,
        )
        .await;
    assert!(!dup.is_error && dup.detail.is_none(), "{}", dup.text);
    let after = s.db.gate_all_rules(s.bot).await.unwrap();
    assert!(after.iter().filter(|r| r.action == "simplified").count() == 1);
}
