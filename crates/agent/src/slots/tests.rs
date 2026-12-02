//! Tests of the per-Bot limit on running threads.

use std::sync::Arc;

use tokio::sync::Semaphore;

use crate::projection::Item;
use crate::test_support::{Setup, Step, new_thread, setup, wait_for};
use crate::{SendMode, ThreadState};

/// A scripted answer that stops after its first piece of text until the
/// test adds permits.
fn gated(s: &Setup, text: &'static str) -> Arc<Semaphore> {
    let gate = Arc::new(Semaphore::new(0));
    s.fake.script(
        1,
        vec![Step::Text(text), Step::Pass(gate.clone()), Step::Done],
    );
    gate
}

async fn threads(s: &Setup, n: usize) -> Vec<i64> {
    let mut v = vec![s.thread];
    while v.len() < n {
        v.push(new_thread(s).await);
    }
    v
}

async fn say(s: &Setup, thread: i64, text: &str) {
    s.agent
        .send(thread, format!("c-{thread}"), text.into(), SendMode::Queue)
        .await
        .unwrap();
}

// FR-thr-3
#[tokio::test]
async fn threads_run_concurrently() {
    let s = setup("slots-concurrent", 1).await;
    let gate = gated(&s, "嗨");
    let ids = threads(&s, 3).await;
    for t in &ids {
        say(&s, *t, "你好").await;
    }
    for t in &ids {
        wait_for(&s.db, *t, "turn.started", 1).await;
        assert_eq!(s.agent.state_of(*t), ThreadState::Running);
    }
    gate.add_permits(3);
    for t in &ids {
        wait_for(&s.db, *t, "turn.ended", 1).await;
    }
}

// FR-thr-3
#[tokio::test]
async fn fourth_thread_waits() {
    let s = setup("slots-fourth", 1).await;
    let gate = gated(&s, "嗨");
    let ids = threads(&s, 5).await;
    for t in &ids {
        say(&s, *t, "你好").await;
    }
    for t in &ids[..3] {
        wait_for(&s.db, *t, "turn.started", 1).await;
    }
    assert_eq!(s.agent.state_of(ids[3]), ThreadState::Queued);
    assert_eq!(s.agent.state_of(ids[4]), ThreadState::Queued);
    let page = s.agent.messages(ids[3], None, 50).await.unwrap();
    assert!(page.queued && !page.running);
    assert_eq!(page.items.len(), 1, "only the message so far");
    // one slot frees up: the one that has waited longest takes it
    gate.add_permits(1);
    wait_for(&s.db, ids[3], "turn.started", 1).await;
    assert_eq!(s.agent.state_of(ids[3]), ThreadState::Running);
    assert_eq!(s.agent.state_of(ids[4]), ThreadState::Queued);
    gate.add_permits(4);
    wait_for(&s.db, ids[4], "turn.ended", 1).await;
    for t in &ids {
        wait_for(&s.db, *t, "turn.ended", 1).await;
    }
}

// FR-thr-3
#[tokio::test]
async fn limit_follows_the_bot_setting_and_stop_leaves_the_line() {
    let s = setup("slots-setting", 1).await;
    let target = anybot_store::Target::Bot(s.bot);
    s.db.set_setting("bot.max_threads", target, 1.into(), "test")
        .await
        .unwrap();
    let gate = gated(&s, "嗨");
    let ids = threads(&s, 2).await;
    say(&s, ids[0], "甲").await;
    say(&s, ids[1], "乙").await;
    wait_for(&s.db, ids[0], "turn.started", 1).await;
    assert_eq!(s.agent.state_of(ids[1]), ThreadState::Queued);
    assert!(s.agent.stop(ids[1]));
    assert_eq!(s.agent.state_of(ids[1]), ThreadState::Idle);
    gate.add_permits(2);
    wait_for(&s.db, ids[0], "turn.ended", 1).await;
    assert_eq!(s.agent.state_of(ids[1]), ThreadState::Idle);
}

// NFR-thr-3, NFR-loop-4
#[tokio::test]
async fn threads_do_not_mix() {
    let s = setup("slots-mix", 1).await;
    let gate = gated(&s, "答");
    let ids = threads(&s, 2).await;
    say(&s, ids[0], "問甲").await;
    say(&s, ids[1], "問乙").await;
    for t in &ids {
        wait_for(&s.db, *t, "turn.started", 1).await;
    }
    gate.add_permits(2);
    for t in &ids {
        wait_for(&s.db, *t, "turn.ended", 1).await;
    }
    for (t, own) in [(ids[0], "問甲"), (ids[1], "問乙")] {
        let page = s.agent.messages(t, None, 50).await.unwrap();
        let said: Vec<&str> = page
            .items
            .iter()
            .filter_map(|i| match i {
                Item::User { text, .. } => Some(text.as_str()),
                Item::Bot { .. } | Item::Notice { .. } | Item::Summary { .. } => None,
            })
            .collect();
        assert_eq!(said, [own]);
        assert_eq!(page.items.len(), 2, "one question and one answer");
    }
    // each model call saw only its own thread's messages
    for (_, req) in s.fake.calls() {
        let text = format!("{:?}", req.messages);
        assert_ne!(text.contains("問甲"), text.contains("問乙"), "{text}");
    }
}
