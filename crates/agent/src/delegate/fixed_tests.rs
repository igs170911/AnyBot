//! Two Bots keep one conversation for their questions (wiki 106, #449 9.1).

use std::time::Duration;

use anybot_provider::Request;
use serde_json::Value;

use super::tests::{add_bot, asking, last, sys};
use crate::SendMode;
use crate::test_support::lp::lp;
use crate::test_support::scripted::Reply;

/// 測試 asks 乙 once per turn; 乙 answers, but hangs when told to hold on.
fn rule(r: &Request) -> Reply {
    if sys(r).contains("你是測試") {
        return if last(r).contains("請問") {
            asking("乙", "問題")
        } else {
            Reply::text("好")
        };
    }
    if last(r).contains("佔著") && !last(r).contains("問題") {
        return Reply {
            hang: true,
            ..Reply::default()
        };
    }
    Reply::text("乙答")
}

async fn users_in(l: &crate::test_support::lp::L, thread: i64) -> Vec<Value> {
    l.db.thread_history(thread)
        .await
        .unwrap()
        .iter()
        .filter(|e| e.data.kind == "chat.user")
        .map(|e| serde_json::from_str(&e.data.body).unwrap())
        .collect()
}

async fn linked_thread(l: &crate::test_support::lp::L, n: usize) -> i64 {
    let done = l.bodies("tool.finished").await;
    done[n]["detail"]["thread_id"].as_i64().unwrap()
}

#[tokio::test]
async fn asking_the_same_bot_twice_uses_one_conversation() {
    let l = lp("ask-fixed", vec![], None, rule).await;
    let b = add_bot(&l, "乙").await;
    l.say("c1", "請問一").await;
    l.wait("turn.ended", 1).await;
    l.idle().await;
    l.say("c2", "請問二").await;
    l.wait("turn.ended", 2).await;
    let (first, second) = (linked_thread(&l, 0).await, linked_thread(&l, 1).await);
    assert_eq!(first, second, "one conversation for the two of them");
    let thread = l.db.get_thread(first).await.unwrap().unwrap();
    assert_eq!(thread.bot_id, b);
    assert_eq!(thread.title(), "@測試");
    assert_eq!(
        users_in(&l, first).await.len(),
        2,
        "both questions are there"
    );
}

#[tokio::test]
async fn after_the_conversation_is_deleted_the_next_question_opens_a_new_one() {
    let l = lp("ask-deleted", vec![], None, rule).await;
    add_bot(&l, "乙").await;
    l.say("c1", "請問一").await;
    l.wait("turn.ended", 1).await;
    l.idle().await;
    let first = linked_thread(&l, 0).await;
    crate::test_support::wait_for(&l.db, first, "turn.ended", 1).await;
    assert!(l.db.delete_thread(first).await.unwrap());
    l.say("c2", "請問二").await;
    l.wait("turn.ended", 2).await;
    let second = linked_thread(&l, 1).await;
    assert_ne!(first, second);
    assert_eq!(users_in(&l, second).await.len(), 1);
}

#[tokio::test]
async fn a_question_waits_while_the_conversation_is_running() {
    let l = lp("ask-busy", vec![], None, rule).await;
    let b = add_bot(&l, "乙").await;
    let t =
        l.db.asked_thread(b, l.bot, "@測試".into())
            .await
            .unwrap()
            .unwrap();
    l.agent
        .send(t.id, "h1".into(), "佔著".into(), SendMode::Queue)
        .await
        .unwrap();
    crate::test_support::wait_for(&l.db, t.id, "turn.started", 1).await;
    l.say("c1", "請問一").await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(users_in(&l, t.id).await.len(), 1, "the question is in line");
    assert!(l.bodies("tool.finished").await.is_empty());
    assert!(l.agent.stop(t.id));
    l.wait("turn.ended", 1).await;
    let users = users_in(&l, t.id).await;
    assert_eq!(users.len(), 2);
    assert_eq!(users[1]["text"], "問題");
    assert_eq!(linked_thread(&l, 0).await, t.id);
}
