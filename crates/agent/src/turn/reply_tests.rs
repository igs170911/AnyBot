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

fn pieces(parts: &[&str]) -> Reply {
    let mut r = Reply::text("");
    r.events = parts
        .iter()
        .map(|p| anybot_provider::Event::TextDelta {
            text: (*p).to_owned(),
        })
        .chain([anybot_provider::Event::Done {
            reason: anybot_provider::DoneReason::Stop,
        }])
        .collect();
    r
}

// FR-rule-6
#[tokio::test]
async fn the_answer_is_fixed_as_it_streams_code_stays_and_the_original_is_kept() {
    let said = ["这是", "软件。\n```\n这是", "代码\n```\n好了", "吗"];
    let l = lp("reply-stream", Vec::new(), None, move |_| pieces(&said)).await;
    l.say("m1", "你好").await;
    l.wait("turn.ended", 1).await;
    let deltas = l.db.turn_deltas(l.thread, 1, u64::MAX).await.unwrap();
    let shown: String = deltas
        .iter()
        .map(|e| {
            let b: serde_json::Value = serde_json::from_str(&e.data.body).unwrap();
            b["text"].as_str().unwrap().to_owned()
        })
        .collect();
    assert_eq!(shown, "這是軟體。\n```\n这是代码\n```\n好了嗎");
    let done = l.bodies("text.done").await.pop().unwrap();
    assert_eq!(done["text"], shown, "what is kept is what was shown");
    assert_eq!(done["original"], "这是软件。\n```\n这是代码\n```\n好了吗");
    assert!(!deltas.is_empty());
}

// FR-rule-12
#[tokio::test]
async fn when_the_user_asks_for_simplified_nothing_is_converted() {
    let l = lp("reply-simplified", Vec::new(), None, |_| {
        Reply::text("这是软件")
    })
    .await;
    l.say("m1", "幫我寫簡體文案").await;
    l.wait("turn.ended", 1).await;
    let done = l.bodies("text.done").await.pop().unwrap();
    assert_eq!(done["text"], "这是软件");
    assert!(done.get("original").is_none());
    assert!(l.bodies("rule.hit").await.is_empty());
}
