//! Tests of sending, queueing and promoting messages.

use std::time::Duration;

use crate::SendMode;
use crate::projection::Item;
use crate::test_support::{Setup, Step, kinds, setup, wait_delta, wait_for};

async fn send(s: &Setup, id: &str, text: &str, mode: SendMode) -> crate::SendOutcome {
    s.agent
        .send(s.thread, id.into(), text.into(), mode)
        .await
        .unwrap()
}

fn user_texts(items: &[Item]) -> Vec<&str> {
    items
        .iter()
        .filter_map(|i| match i {
            Item::User { text, .. } => Some(text.as_str()),
            Item::Bot { .. } => None,
        })
        .collect()
}

async fn wait_idle(s: &Setup) {
    for _ in 0..400 {
        if !s.agent.is_running(s.thread) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    unreachable!("still running");
}

#[tokio::test]
async fn queued_message_runs_next_turn() {
    let s = setup("queue-next", 1).await;
    s.fake.script(
        1,
        vec![
            Step::Text("一"),
            Step::Wait(Duration::from_millis(300)),
            Step::Done,
        ],
    );
    send(&s, "a", "第一句", SendMode::Queue).await;
    wait_for(&s.db, s.thread, "turn.started", 1).await;
    let out = send(&s, "b", "第二句", SendMode::Queue).await;
    assert!(out.queued);
    let page = s.agent.messages(s.thread, None, 50).await.unwrap();
    assert_eq!(page.queue.len(), 1);
    assert_eq!(page.queue[0].text, "第二句");
    wait_for(&s.db, s.thread, "turn.ended", 2).await;
    wait_idle(&s).await;
    let page = s.agent.messages(s.thread, None, 50).await.unwrap();
    assert!(page.queue.is_empty());
    assert_eq!(user_texts(&page.items), ["第一句", "第二句"]);
    // the second turn saw both questions and the first answer
    let calls = s.fake.calls();
    assert_eq!(calls.len(), 2);
    assert_eq!(calls[1].1.messages.len(), 4);
}

#[tokio::test]
async fn immediate_interject_restarts() {
    let s = setup("queue-now", 1).await;
    s.fake.script(1, vec![Step::Text("慢慢寫"), Step::Hang]);
    send(&s, "a", "第一句", SendMode::Queue).await;
    wait_delta(&s).await;
    s.fake.script(1, vec![Step::Text("新答案"), Step::Done]);
    let out = send(&s, "b", "改問這個", SendMode::Now).await;
    assert!(out.queued);
    wait_for(&s.db, s.thread, "turn.ended", 2).await;
    wait_idle(&s).await;
    let page = s.agent.messages(s.thread, None, 50).await.unwrap();
    assert_eq!(user_texts(&page.items), ["第一句", "改問這個"]);
    let texts: Vec<(&str, bool)> = page
        .items
        .iter()
        .filter_map(|i| match i {
            Item::Bot {
                text, interrupted, ..
            } => Some((text.as_str(), *interrupted)),
            Item::User { .. } => None,
        })
        .collect();
    assert_eq!(texts, [("慢慢寫", true), ("新答案", false)]);
    assert!(page.queue.is_empty());
}

#[tokio::test]
async fn cancel_queued() {
    let s = setup("queue-cancel", 1).await;
    s.fake.script(
        1,
        vec![
            Step::Text("一"),
            Step::Wait(Duration::from_millis(300)),
            Step::Done,
        ],
    );
    send(&s, "a", "第一句", SendMode::Queue).await;
    wait_for(&s.db, s.thread, "turn.started", 1).await;
    let q = send(&s, "b", "要取消的", SendMode::Queue).await;
    assert!(s.agent.cancel_queued(s.thread, q.seq).await.unwrap());
    assert!(!s.agent.cancel_queued(s.thread, q.seq).await.unwrap());
    assert!(!s.agent.cancel_queued(s.thread, 9999).await.unwrap());
    wait_for(&s.db, s.thread, "turn.ended", 1).await;
    wait_idle(&s).await;
    let k = kinds(&s.db, s.thread).await;
    assert_eq!(k.iter().filter(|k| *k == "turn.ended").count(), 1);
    let page = s.agent.messages(s.thread, None, 50).await.unwrap();
    assert_eq!(user_texts(&page.items), ["第一句"]);
    assert!(page.queue.is_empty());
}

#[tokio::test]
async fn promoted_queue_item_goes_first() {
    let s = setup("queue-promote", 1).await;
    s.fake.script(1, vec![Step::Text("一"), Step::Hang]);
    send(&s, "a", "第一句", SendMode::Queue).await;
    wait_delta(&s).await;
    send(&s, "b", "排隊甲", SendMode::Queue).await;
    let q2 = send(&s, "c", "排隊乙", SendMode::Queue).await;
    s.fake.script(1, vec![Step::Text("好"), Step::Done]);
    assert!(s.agent.promote_queued(s.thread, q2.seq).await.unwrap());
    wait_for(&s.db, s.thread, "turn.ended", 2).await;
    wait_idle(&s).await;
    let page = s.agent.messages(s.thread, None, 50).await.unwrap();
    assert_eq!(user_texts(&page.items), ["第一句", "排隊乙", "排隊甲"]);
}

#[tokio::test]
async fn duplicate_client_id_once() {
    let s = setup("queue-dup", 1).await;
    let a = send(&s, "same", "只算一次", SendMode::Queue).await;
    let b = send(&s, "same", "只算一次", SendMode::Queue).await;
    assert!(!a.duplicate);
    assert!(b.duplicate);
    assert_eq!(a.seq, b.seq);
    wait_for(&s.db, s.thread, "turn.ended", 1).await;
    wait_idle(&s).await;
    let k = kinds(&s.db, s.thread).await;
    assert_eq!(k.iter().filter(|k| *k == "chat.user").count(), 1);
    assert_eq!(k.iter().filter(|k| *k == "turn.started").count(), 1);
}
