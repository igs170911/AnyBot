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
            Item::Bot { .. } | Item::Notice { .. } | Item::Summary { .. } | Item::Margin { .. } => {
                None
            }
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

// FR-loop-7, NFR-loop-4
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

// FR-loop-6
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
            Item::User { .. }
            | Item::Notice { .. }
            | Item::Summary { .. }
            | Item::Margin { .. } => None,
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

// FR-chat-11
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

#[tokio::test]
async fn running_flag_matches_turn_events() {
    let s = setup("running-flag", 1).await;
    let gate = std::sync::Arc::new(tokio::sync::Notify::new());
    s.fake.script(
        1,
        vec![Step::Text("好"), Step::Gate(gate.clone()), Step::Done],
    );
    let first = send(&s, "a", "一", SendMode::Queue).await;
    assert!(!first.queued);
    // Registered before send returned, so before any turn event can exist.
    assert!(s.agent.is_running(s.thread));
    wait_for(&s.db, s.thread, "turn.started", 1).await;
    assert!(s.agent.is_running(s.thread));
    // A second quick send queues behind the running turn.
    let second = send(&s, "b", "二", SendMode::Queue).await;
    assert!(second.queued);
    assert_eq!(
        kinds(&s.db, s.thread)
            .await
            .iter()
            .filter(|k| *k == "turn.started")
            .count(),
        1
    );
    gate.notify_one();
    // Whenever a page says idle, every turn in it has ended and the queued
    // message has become its own turn.
    let mut polls = 0u32;
    loop {
        let page = s.agent.messages(s.thread, None, 50).await.unwrap();
        let running_bot = page.items.iter().any(|i| {
            matches!(
                i,
                Item::Bot {
                    status: crate::projection::Status::Running,
                    ..
                }
            )
        });
        if !page.running {
            assert!(
                !running_bot,
                "idle page with a running turn: {:?}",
                page.items
            );
            if kinds(&s.db, s.thread)
                .await
                .iter()
                .filter(|k| *k == "turn.ended")
                .count()
                == 2
            {
                break;
            }
        }
        polls += 1;
        assert!(polls < 200_000, "turns never ended");
        if page.running && polls.is_multiple_of(50) {
            gate.notify_one();
        }
        tokio::task::yield_now().await;
    }
    assert!(!s.agent.is_running(s.thread));
}

/// Many short turns polled from another thread: an idle page must never
/// show a turn that is still running.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn idle_page_never_shows_a_running_turn() {
    let s = setup("idle-page", 1).await;
    s.fake.script(1, vec![Step::Done]);
    for n in 0..60 {
        let sent = send(&s, &format!("m{n}"), "嗨", SendMode::Queue).await;
        assert!(!sent.queued);
        for _ in 0..100_000 {
            let page = s.agent.messages(s.thread, None, 50).await.unwrap();
            let open = page.items.iter().any(|i| {
                matches!(
                    i,
                    Item::Bot {
                        status: crate::projection::Status::Running,
                        ..
                    }
                )
            });
            if !page.running {
                assert!(!open, "idle page with a running turn: {:?}", page.items);
                break;
            }
        }
        assert!(!s.agent.is_running(s.thread));
    }
}

#[tokio::test]
async fn queued_now_flag() {
    let s = setup("queue-flag", 1).await;
    s.fake.script(1, vec![Step::Text("一"), Step::Hang]);
    send(&s, "a", "第一句", SendMode::Queue).await;
    wait_delta(&s).await;
    send(&s, "b", "排隊", SendMode::Queue).await;
    let page = s.agent.messages(s.thread, None, 50).await.unwrap();
    assert_eq!(page.queue.len(), 1);
    assert!(!page.queue[0].now);
    s.agent.stop_and_return(s.thread).await.unwrap();
    wait_idle(&s).await;
    s.fake.script(1, vec![Step::Text("二"), Step::Hang]);
    send(&s, "c", "又一句", SendMode::Queue).await;
    wait_delta(&s).await;
    s.fake.script(1, vec![Step::Text("三"), Step::Hang]);
    send(&s, "d", "馬上", SendMode::Now).await;
    // the turn is restarted at once, so the flag is on the stored event
    let events = s.db.thread_interjections(s.thread).await.unwrap();
    let flagged = events
        .iter()
        .filter(|e| e.data.kind == "interject.queued")
        .filter(|e| e.data.body.contains("\"now\":true"))
        .count();
    assert_eq!(flagged, 1);
    s.agent.stop_and_return(s.thread).await.unwrap();
}

// FR-chat-15
#[tokio::test]
async fn stop_returns_queued_text() {
    let s = setup("queue-stop", 1).await;
    s.fake.script(1, vec![Step::Text("慢慢寫"), Step::Hang]);
    send(&s, "a", "第一句", SendMode::Queue).await;
    wait_delta(&s).await;
    send(&s, "b", "排隊甲", SendMode::Queue).await;
    send(&s, "c", "排隊乙", SendMode::Queue).await;
    let (stopped, returned) = s.agent.stop_and_return(s.thread).await.unwrap();
    assert!(stopped);
    assert_eq!(returned, ["排隊甲", "排隊乙"]);
    wait_idle(&s).await;
    let page = s.agent.messages(s.thread, None, 50).await.unwrap();
    // nothing became a new turn: only the first question and its stopped answer
    assert_eq!(user_texts(&page.items), ["第一句"]);
    assert!(page.queue.is_empty());
    assert_eq!(s.fake.calls().len(), 1);
    let again = s.agent.stop_and_return(s.thread).await.unwrap();
    assert_eq!(again, (false, vec![]));
}

// FR-wf-22: the open canvas goes along with a message, a queued one too
#[tokio::test]
async fn the_open_canvas_goes_along_even_when_queued() {
    let s = setup("queue-canvas", 1).await;
    s.fake.script(
        1,
        vec![
            Step::Text("一"),
            Step::Wait(Duration::from_millis(300)),
            Step::Done,
        ],
    );
    let canvas = serde_json::json!({ "id": 3, "name": "晨報" });
    let beside = |id: &str, text: &str| {
        s.agent.send_beside(
            s.thread,
            id.into(),
            text.into(),
            SendMode::Queue,
            Vec::new(),
            Some(canvas.clone()),
        )
    };
    beside("a", "第一句").await.unwrap();
    wait_for(&s.db, s.thread, "turn.started", 1).await;
    assert!(beside("b", "第二句").await.unwrap().queued);
    wait_for(&s.db, s.thread, "turn.ended", 2).await;
    let users =
        s.db.thread_events_of_kind(s.thread, "chat.user", 0, u64::MAX)
            .await
            .unwrap();
    assert_eq!(users.len(), 2);
    for u in users {
        let b: serde_json::Value = serde_json::from_str(&u.data.body).unwrap();
        assert_eq!(b["canvas"], canvas);
    }
}
