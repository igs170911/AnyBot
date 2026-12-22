//! How a turn's end reaches the work that waited for it.

use serde_json::{Value, json};

use super::TurnEnd;
use crate::test_support::ev;
use crate::test_support::lp::{L, lp};
use crate::test_support::scripted::Reply;

async fn talk(name: &str) -> L {
    lp(name, vec![], None, |_| Reply::text("自己回的")).await
}

/// A conversation whose one turn ended the way `body` says.
async fn ended(name: &str, body: Value) -> TurnEnd {
    let l = talk(name).await;
    let turn = Some(1);
    for (turn, kind, body) in [
        (None, "chat.user", json!({ "text": "做" })),
        (turn, "turn.started", json!({})),
        (turn, "text.done", json!({ "text": "好了" })),
        (turn, "turn.ended", body),
    ] {
        l.db.append(ev(l.thread, turn, kind, &body)).await.unwrap();
    }
    l.agent.turn_end(l.thread).await.unwrap()
}

#[tokio::test]
async fn an_answer_a_stop_and_a_failure_are_told_apart() {
    assert_eq!(
        ended("answer-done", json!({ "reason": "done" })).await,
        TurnEnd::Done("好了".into())
    );
    assert_eq!(
        ended("answer-stopped", json!({ "reason": "stopped" })).await,
        TurnEnd::Stopped
    );
    let failed = json!({ "reason": "failed", "error_kind": "server", "message": "服務壞了" });
    assert_eq!(
        ended("answer-failed", failed).await,
        TurnEnd::Failed("服務壞了".into())
    );
}

// INV-rule-3
#[tokio::test]
async fn an_answer_that_was_not_verified_is_never_called_done() {
    for how in ["unverified", "partial", "blocked"] {
        let end = ended(
            &format!("answer-{how}"),
            json!({ "reason": "done", "assessment": how }),
        )
        .await;
        assert_eq!(end, TurnEnd::Unverified("好了".into()), "{how}");
    }
}

#[tokio::test]
async fn a_message_a_restart_left_unread_is_answered_first() {
    let l = talk("answer-unread").await;
    let said = ev(l.thread, None, "chat.user", &json!({ "text": "做" }));
    l.db.append(said).await.unwrap();
    assert_eq!(
        l.agent.turn_end(l.thread).await.unwrap(),
        TurnEnd::Done("自己回的".into())
    );
}

#[tokio::test]
async fn nothing_was_ever_said_does_not_wait_forever() {
    let l = talk("answer-empty").await;
    assert_eq!(
        l.agent.turn_end(l.thread).await.unwrap(),
        TurnEnd::Failed(String::new())
    );
}
