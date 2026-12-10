//! A full disk pauses the Bots (wiki 11, 「磁碟滿了」).

use std::sync::Arc;
use std::time::Duration;

use anybot_store::NewEvent;
use tokio::sync::Semaphore;

use crate::test_support::{Step, setup, wait_for};
use crate::{Error, SendMode, ThreadState};

fn is_disk_full(e: &Error) -> bool {
    matches!(e, Error::Store(anybot_store::Error::DiskFull))
}

async fn until_idle(s: &crate::test_support::Setup) {
    for _ in 0..400 {
        if s.agent.state_of(s.thread) == ThreadState::Idle {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    unreachable!("the turn did not stop");
}

#[tokio::test]
async fn a_full_disk_stops_the_running_turn_and_refuses_new_ones_until_writes_work_again() {
    let s = setup("pause-disk-full", 1).await;
    let gate = Arc::new(Semaphore::new(0));
    s.fake.script(
        1,
        vec![Step::Text("嗨"), Step::Pass(gate.clone()), Step::Done],
    );
    tokio::spawn(s.agent.clone().pause_while_disk_full());
    s.agent
        .send(s.thread, "c1".into(), "你好".into(), SendMode::Queue)
        .await
        .unwrap();
    wait_for(&s.db, s.thread, "turn.started", 1).await;

    // the disk fills: the next write is refused, the state is set, the turn is stopped
    s.db.simulate_disk_full(true);
    let refused =
        s.db.append(NewEvent::new("chat.notice", "bot", "{\"text\":\"x\"}"))
            .await;
    assert!(refused.is_err_and(|e| e.is_disk_full()));
    assert!(s.db.disk_full());
    gate.add_permits(1);
    until_idle(&s).await;

    // a new message is refused with the coded error, nothing is written
    let before = s.db.tail_seq().await.unwrap();
    let out = s
        .agent
        .send(s.thread, "c2".into(), "還在嗎".into(), SendMode::Queue)
        .await;
    assert!(out.is_err_and(|e| is_disk_full(&e)));
    assert!(
        s.agent
            .regenerate(s.thread)
            .await
            .is_err_and(|e| is_disk_full(&e))
    );
    assert_eq!(s.db.tail_seq().await.unwrap(), before);

    // still full: the retry fails and the state stays
    assert!(!s.db.probe_disk().await);
    assert!(s.db.disk_full());

    // space again: one successful write clears it, the Bot stays idle and takes messages
    s.db.simulate_disk_full(false);
    assert!(s.db.probe_disk().await);
    assert!(!s.db.disk_full());
    assert_eq!(s.agent.state_of(s.thread), ThreadState::Idle);
    s.fake.script(1, vec![Step::Text("好"), Step::Done]);
    s.agent
        .send(s.thread, "c3".into(), "再來".into(), SendMode::Queue)
        .await
        .unwrap();
}
