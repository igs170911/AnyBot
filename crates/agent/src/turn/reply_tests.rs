//! The rules that run on the answer before it is sent (09-2).

use crate::test_support::lp::lp;
use crate::test_support::scripted::Reply;

// FR-rule-2, FR-rule-11, FR-rule-14
#[tokio::test]
async fn an_answer_in_simplified_chinese_is_kept_in_traditional() {
    let l = lp("reply-trad", Vec::new(), None, |_| Reply::text("这是软件")).await;
    l.say("m1", "你好").await;
    l.wait("turn.ended", 1).await;
    let done = l.bodies("text.done").await.pop().unwrap();
    assert_eq!(done["text"], "這是軟體");
    let hits = l.bodies("rule.hit").await;
    assert_eq!(hits.len(), 1, "{hits:?}");
    assert_eq!(
        (hits[0]["phase"].as_str(), hits[0]["how"].as_str()),
        (Some("reply"), Some("fix"))
    );
    let rules = l.db.gate_text_rules(l.bot).await.unwrap();
    assert_eq!(rules[0].hits, 1, "the hit is counted");
}
