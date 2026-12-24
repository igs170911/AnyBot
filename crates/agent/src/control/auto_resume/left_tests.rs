//! Tests of what a restart does with the background commands that ended with it, alone and together with everything
//! else a conversation can wait for.

use anybot_provider::Request;
use serde_json::json;

use super::tests::{cut_off_at_once, plain, said, wrote};
use crate::test_support::ev;
use crate::test_support::lp::{L, lp};
use crate::test_support::scripted::Reply;

/// A background command begun before the restart, on machine `on` or here.
async fn began(l: &L, id: u64, on: Option<i64>) {
    let mut b = json!({ "id": id, "command": "render", "interactive": false });
    if let Some(m) = on {
        b["machine"] = json!(m);
        b["hand_seq"] = json!(id);
    }
    let mut e = ev(l.thread, None, "job.started", &b);
    e.bot_id = Some(l.bot);
    l.db.append(e).await.unwrap();
}

/// The AnyBot before the restart is gone afterwards: in these tests it is still in memory, so it is kept from
/// hearing of the commands and waking the Bot itself, first. Call it before the first turn.
fn will_restart(l: &L) {
    l.agent
        .inner
        .watching
        .store(true, std::sync::atomic::Ordering::Relaxed);
}

/// AnyBot started again on the same data.
async fn restarted(l: &L) -> crate::Agent {
    tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    let again =
        crate::Agent::with_toolbox(l.db.clone(), l.gw.clone(), anybot_tools::Toolbox::empty());
    again.watch_jobs();
    again
}

async fn idle(agent: &crate::Agent, thread: i64) {
    while agent.active(thread).is_some() {
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }
}

// INV-job-3
#[tokio::test]
async fn a_bot_that_waited_for_a_command_hears_that_the_restart_ended_it() {
    let rule = |r: &Request| {
        let told = format!("{:?}", r.messages).contains("背景指令 #1 沒有做完");
        Reply::text(if told {
            "它沒做完"
        } else {
            "好了跟你說"
        })
    };
    let l = lp("auto-resume-job", vec![], None, rule).await;
    will_restart(&l);
    l.say("c1", "算圖，好了跟我說").await;
    l.wait("turn.ended", 1).await;
    l.idle().await;
    began(&l, 1, None).await;
    let again = restarted(&l).await;
    assert_eq!(again.resume_interrupted(0).await.unwrap(), [l.thread]);
    l.wait("turn.ended", 2).await;
    assert_eq!(l.bodies("text.done").await[1]["text"], "它沒做完");
    assert_eq!(l.bodies("job.ended").await[0]["by"], "restart");
}

// INV-job-3
#[tokio::test]
async fn an_open_terminal_the_restart_ended_is_told_without_waking_the_bot() {
    let l = lp("auto-resume-pty", vec![], None, plain).await;
    let b = json!({ "id": 1, "command": "ssh gpu", "interactive": true });
    l.db.append(ev(l.thread, None, "job.started", &b))
        .await
        .unwrap();
    let again = restarted(&l).await;
    assert!(again.resume_interrupted(0).await.unwrap().is_empty());
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    assert!(l.bodies("turn.started").await.is_empty());
    assert_eq!(l.bodies("loop.hint").await.len(), 1);
}

// INV-job-3
#[tokio::test]
async fn a_turn_already_running_hears_of_the_lost_command_once() {
    let slow = |_: &Request| Reply::text("好").after(std::time::Duration::from_millis(300));
    let l = lp("auto-resume-job-busy", vec![], None, slow).await;
    began(&l, 1, None).await;
    let again = restarted(&l).await;
    again.hold_cut_off_work();
    let mode = crate::SendMode::Queue;
    let sent = again.send(l.thread, "c1".into(), "好了嗎".into(), mode);
    sent.await.unwrap();
    l.wait("turn.started", 1).await;
    assert!(again.resume_interrupted(0).await.unwrap().is_empty());
    l.wait("turn.ended", 2).await;
    idle(&again, l.thread).await;
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    assert_eq!(l.bodies("turn.started").await.len(), 2);
    let told = l.bodies("loop.hint").await;
    assert_eq!(told.len(), 1, "{told:?}");
}

/// What a conversation waited for when AnyBot stopped.
#[derive(Debug, Clone, Copy)]
struct Left {
    cut: bool,
    unread: bool,
    queued: usize,
    /// Commands here, and on a hand.
    jobs: (u64, u64),
}

/// The log of a conversation left so, and a hand that is still there.
async fn leave(l: &L, left: Left) {
    let caps = "{}".to_owned();
    let hand =
        l.db.add_machine("nas".into(), "k".into(), "f".into(), caps, "1".into())
            .await
            .unwrap();
    for id in 0..left.jobs.0 {
        began(l, id, None).await;
    }
    for id in 0..left.jobs.1 {
        began(l, 100 + id, Some(hand)).await;
    }
    if left.cut {
        cut_off_at_once(l, &[]).await;
    } else if left.unread {
        wrote(l, "chat.user", "做").await;
    }
    for i in 0..left.queued {
        wrote(l, "interject.queued", &format!("排{i}")).await;
    }
}

// INV-turn-7, INV-job-3, INV-turn-2
#[test]
fn whatever_a_conversation_waited_for_a_restart_begins_one_turn_and_tells_each_thing_once() {
    use proptest::prelude::*;
    let n = std::sync::atomic::AtomicU32::new(0);
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    let left = (any::<bool>(), any::<bool>(), 0usize..3, (0u64..3, 0u64..2)).prop_map(
        |(cut, unread, queued, jobs)| Left {
            cut,
            unread,
            queued,
            jobs,
        },
    );
    proptest!(ProptestConfig::with_cases(24), |(left in left)| {
        let k = n.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        rt.block_on(async {
            let l = lp(&format!("auto-resume-any{k}"), vec![], None, plain).await;
            will_restart(&l);
            leave(&l, left).await;
            let again = restarted(&l).await;
            let went = again.resume_interrupted(0).await.unwrap();
            idle(&again, l.thread).await;
            tokio::time::sleep(std::time::Duration::from_millis(30)).await;
            idle(&again, l.thread).await;
            let waits = left.cut || left.unread || left.queued > 0 || left.jobs.0 > 0;
            prop_assert_eq!(went.len(), usize::from(waits));
            // the queue is read after a turn that goes on, and by the one turn otherwise
            let after = left.queued > 0 && (left.cut || left.unread);
            let turns = usize::from(left.cut) + usize::from(waits) + usize::from(after);
            let began = l.bodies("turn.started").await.len();
            prop_assert_eq!(began, turns, "{:?}", l.kinds().await);
            prop_assert_eq!(l.bodies("turn.ended").await.len(), turns);
            let read = said(&l).await;
            prop_assert_eq!(read.len(), usize::from(left.cut || left.unread) + left.queued);
            // commands here ended with the restart and are told once; those of the hand are still running
            let ended = l.bodies("job.ended").await;
            prop_assert_eq!(ended.len() as u64, left.jobs.0);
            let told: usize = l.bodies("loop.hint").await.iter()
                .filter_map(|b| b["jobs"].as_array().map(Vec::len)).sum();
            prop_assert_eq!(told as u64, left.jobs.0);
            prop_assert!(again.resume_interrupted(0).await.unwrap().is_empty());
            Ok(())
        })?;
    });
}
