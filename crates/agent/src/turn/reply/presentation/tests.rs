//! Tests for the automatic presentation closed loop (INV-ui-2, INV-ui-5).

use anybot_provider::Request;
use serde_json::json;

use crate::test_support::lp::lp;
use crate::test_support::scripted::Reply;

// INV-ui-2
#[tokio::test]
async fn a_plain_answer_records_a_text_decision() {
    let rule = |_: &Request| Reply::text("好");
    let l = lp("presentation-shadow", Vec::new(), None, rule).await;
    l.say("c1", "你好").await;
    l.wait("turn.ended", 1).await;
    let decided = l.bodies("presentation.decided").await;
    assert_eq!(decided.len(), 1);
    assert_eq!(decided[0]["eligible"], json!(false));
    assert_eq!(decided[0]["kind"], json!("text"));
    assert_eq!(decided[0]["mode"], json!("rich"));
    assert!(l.bodies("ui.surface.created").await.is_empty());
    assert!(l.bodies("presentation.fallback").await.is_empty());
}

// INV-ui-5
#[tokio::test]
async fn valid_anybot_ui_block_emits_surface_and_rendered_event() {
    let answer = r#"以下是試算結果：
```anybot-ui
{
  "schema_version": 1,
  "surface_id": "auto-calc-1",
  "revision": 1,
  "title": "Loan",
  "fallback_text": "Monthly payment",
  "root": "root",
  "nodes": [
    { "id": "root", "type": "stat", "props": { "label": "Monthly", "value": "$5058" } }
  ]
}
```"#;
    let rule = move |_: &Request| Reply::text(answer);
    let l = lp("presentation-auto-ok", Vec::new(), None, rule).await;
    l.say("c1", "幫我算房貸").await;
    l.wait("turn.ended", 1).await;

    let created = l.bodies("ui.surface.created").await;
    assert_eq!(created.len(), 1);
    assert_eq!(created[0]["surface_id"], json!("auto-calc-1"));
    let rendered = l.bodies("presentation.rendered").await;
    assert_eq!(rendered.len(), 1);
    assert_eq!(rendered[0]["surface_id"], json!("auto-calc-1"));
    assert!(l.bodies("presentation.fallback").await.is_empty());
}

// INV-ui-5
#[tokio::test]
async fn invalid_anybot_ui_block_falls_back_without_blocking_the_answer() {
    let answer = r#"參考如下：
```anybot-ui
{
  "schema_version": 1,
  "surface_id": "bad-1",
  "revision": 1,
  "title": "Bad",
  "fallback_text": "Plain text",
  "root": "root",
  "nodes": [
    { "id": "root", "type": "text", "props": { "href": "javascript:alert(1)" } }
  ]
}
```"#;
    let rule = move |_: &Request| Reply::text(answer);
    let l = lp("presentation-auto-fallback", Vec::new(), None, rule).await;
    l.say("c1", "幫我整理").await;
    l.wait("turn.ended", 1).await;

    assert!(l.bodies("ui.surface.created").await.is_empty());
    let fallback = l.bodies("presentation.fallback").await;
    assert_eq!(fallback.len(), 1);
    assert_eq!(fallback[0]["kind"], json!("surface"));
}
