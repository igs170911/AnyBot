//! The presentation decision of a plain answer is recorded as text (INV-ui-2).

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
}
