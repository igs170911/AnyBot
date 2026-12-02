//! Tests of messages sent while a turn works (#292): how the model reads
//! them, and the turn not ending while one waits.

use std::time::Duration;

use serde_json::json;

use crate::SendMode;
use crate::test_support::ev;
use crate::test_support::lp::lp;
use crate::test_support::scripted::{Probe, Reply, all_text, results_in};
use anybot_provider::{Part, Request, Role};
use anybot_store::Event;

// FR-loop-6
#[tokio::test]
async fn an_interjection_during_the_last_answer_keeps_the_turn_going() {
    let rule = |r: &Request| {
        let user = all_text(r, Role::User);
        if user.contains("改成藍色") {
            Reply::text("好，改成藍色")
        } else if results_in(r) == 0 {
            Reply::calls(&[("x1", "look", json!({}))])
        } else {
            // the answer that would end the turn takes a while
            Reply::text("做好了紅色").after(Duration::from_millis(300))
        }
    };
    let l = lp("interject-end", vec![Probe::ok("look")], None, rule).await;
    l.say("c1", "做").await;
    l.wait("tool.finished", 1).await;
    tokio::time::sleep(Duration::from_millis(80)).await;
    l.agent
        .send(l.thread, "c2".into(), "改成藍色".into(), SendMode::Now)
        .await
        .unwrap();
    l.wait("turn.ended", 1).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(l.bodies("turn.ended").await.len(), 1, "one turn");
    assert_eq!(l.ended().await["reason"], "done");
    let steps = l.gw.steps();
    assert_eq!(steps.len(), 3);
    let asked = all_text(&steps[2], Role::User);
    assert!(asked.contains("使用者在你做事時傳了訊息") && asked.contains("先回答他"));
    // what the model said before it read the message stays before it
    assert!(all_text(&steps[2], Role::Assistant).contains("做好了紅色"));
    let done = l.bodies("text.done").await;
    assert_eq!(done[0]["final"], "好，改成藍色");
}

#[test]
fn an_interjection_is_wrapped_when_the_conversation_is_built_again() {
    let at = |seq: u64, kind: &str, body: serde_json::Value| Event {
        seq,
        at_ms: 0,
        data: ev(1, None, kind, &body),
    };
    let events = vec![
        at(1, "chat.user", json!({ "text": "做" })),
        at(
            2,
            "chat.user",
            json!({ "text": "等等", "interjected": true }),
        ),
    ];
    let m = crate::build_messages("", &events);
    let Part::Text(first) = &m[1].content[0] else {
        unreachable!()
    };
    let Part::Text(second) = &m[1].content[1] else {
        unreachable!()
    };
    assert_eq!(first, "做");
    assert_eq!(second, &crate::words::interjected("等等"));
}
