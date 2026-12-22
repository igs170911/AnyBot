//! Tests of going on after a restart.

use anybot_provider::Request;
use anybot_store::{Event, NewEvent};
use serde_json::json;

use super::cuts_in_a_row;
use crate::test_support::ev;
use crate::test_support::lp::{L, lp};
use crate::test_support::scripted::{Probe, Reply, results_in};

fn end(kind: &str) -> Event {
    Event {
        seq: 0,
        at_ms: 0,
        data: NewEvent::new(
            "turn.ended",
            "bot",
            json!({ "error_kind": kind }).to_string(),
        ),
    }
}

// FR-loop-17
#[test]
fn only_the_newest_cut_offs_in_a_row_count() {
    assert_eq!(cuts_in_a_row(&[]), 0);
    let ends = [
        end("interrupted"),
        end(""),
        end("interrupted"),
        end("interrupted"),
    ];
    assert_eq!(cuts_in_a_row(&ends), 2);
    assert_eq!(cuts_in_a_row(&ends[..2]), 0);
}

/// A turn the server never finished (started, a step, no end) in a conversation of its own.
async fn cut_off(l: &L, ends: &[&str]) {
    cut_off_at_once(l, ends).await;
    let turn = Some(i64::try_from(ends.len()).unwrap() + 1);
    l.db.append(ev(l.thread, turn, "step.model", &json!({})))
        .await
        .unwrap();
}

/// The same, cut off while the model was still thinking about its first step.
async fn cut_off_at_once(l: &L, ends: &[&str]) {
    let said = ev(l.thread, None, "chat.user", &json!({ "text": "做" }));
    l.db.append(said).await.unwrap();
    for (i, kind) in ends.iter().enumerate() {
        let turn = Some(i64::try_from(i).unwrap() + 1);
        l.db.append(ev(l.thread, turn, "turn.started", &json!({})))
            .await
            .unwrap();
        let body = json!({ "reason": "interrupted", "error_kind": kind });
        l.db.append(ev(l.thread, turn, "turn.ended", &body))
            .await
            .unwrap();
    }
    let turn = Some(i64::try_from(ends.len()).unwrap() + 1);
    let mut started = ev(l.thread, turn, "turn.started", &json!({}));
    started.bot_id = Some(l.bot);
    l.db.append(started).await.unwrap();
}

fn plain(_: &Request) -> Reply {
    Reply::text("做好了")
}

// FR-loop-17
#[tokio::test]
async fn a_cut_off_turn_goes_on_by_itself_after_a_restart() {
    let l = lp("auto-resume", vec![], None, plain).await;
    cut_off(&l, &[]).await;
    let went = l.agent.resume_interrupted(0).await.unwrap();
    assert_eq!(went, [l.thread]);
    l.wait("turn.ended", 2).await;
    let ends = l.bodies("turn.ended").await;
    assert_eq!(ends[0]["error_kind"], "interrupted");
    assert_eq!(ends[1]["reason"], "done");
}

// FR-loop-17
#[tokio::test]
async fn the_third_cut_in_a_row_is_left_for_the_person() {
    let l = lp("auto-resume-loop", vec![], None, plain).await;
    cut_off(&l, &["interrupted", "interrupted"]).await;
    assert!(l.agent.resume_interrupted(0).await.unwrap().is_empty());
    // the open turn was closed, nothing runs
    let ends = l.bodies("turn.ended").await;
    assert_eq!(ends.len(), 3);
    assert!(!l.agent.is_running(l.thread));
}

// FR-loop-17: the page reconnects right after a restart and opens the conversation before the resume runs
#[tokio::test]
async fn opening_the_conversation_before_the_resume_leaves_the_turn_for_it() {
    let l = lp("auto-resume-open", vec![], None, plain).await;
    cut_off(&l, &[]).await;
    l.agent.hold_cut_off_work();
    l.agent.open_thread(l.bot, None).await.unwrap();
    assert!(l.bodies("turn.ended").await.is_empty());
    let went = l.agent.resume_interrupted(0).await.unwrap();
    assert_eq!(went, [l.thread]);
    l.wait("turn.ended", 2).await;
    assert_eq!(l.bodies("turn.ended").await[1]["reason"], "done");
    // after the resume, opening closes a turn left open again (a crash) as before
    assert!(
        !l.agent
            .inner
            .holding
            .load(std::sync::atomic::Ordering::Acquire)
    );
}

// bug: b1a5c589
#[test]
fn however_often_the_page_opens_the_conversation_before_the_resume_the_turn_is_left_for_it() {
    use proptest::prelude::*;
    let n = std::sync::atomic::AtomicU32::new(0);
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    proptest!(ProptestConfig::with_cases(8), |(opens in 1usize..4, prior in 0usize..2)| {
        let k = n.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        rt.block_on(async {
            let l = lp(&format!("auto-resume-prop{k}"), vec![], None, plain).await;
            let before: Vec<&str> = vec!["interrupted"; prior];
            cut_off(&l, &before).await;
            l.agent.hold_cut_off_work();
            for _ in 0..opens {
                l.agent.open_thread(l.bot, None).await.unwrap();
            }
            prop_assert_eq!(l.bodies("turn.ended").await.len(), prior, "opening closed the cut-off turn");
            let went = l.agent.resume_interrupted(0).await.unwrap();
            prop_assert_eq!(went, vec![l.thread]);
            l.wait("turn.ended", prior + 2).await;
            let last = l.bodies("turn.ended").await.pop().unwrap();
            prop_assert_eq!(last["reason"].as_str(), Some("done"));
            Ok(())
        })?;
    });
}

// FR-loop-17
#[tokio::test]
async fn a_turn_cut_off_during_its_first_call_goes_on_too() {
    let l = lp("auto-resume-first", vec![], None, plain).await;
    cut_off_at_once(&l, &[]).await;
    assert_eq!(l.agent.resume_interrupted(0).await.unwrap(), [l.thread]);
    l.wait("turn.ended", 2).await;
    let ends = l.bodies("turn.ended").await;
    assert_eq!(ends[0]["reason"], "interrupted");
    assert_eq!(ends[1]["reason"], "done");
    // the same three in a row are the limit
    let l = lp("auto-resume-first-loop", vec![], None, plain).await;
    cut_off_at_once(&l, &["interrupted", "interrupted"]).await;
    assert!(l.agent.resume_interrupted(0).await.unwrap().is_empty());
    assert!(!l.agent.is_running(l.thread));
}

// INV-op-4, FR-loop-18: a tool begun while the model was still writing its first call may have run
#[tokio::test]
async fn a_tool_begun_during_the_first_call_is_not_run_again_after_the_restart() {
    let act = Probe::ok("act");
    let rule = |r: &Request| {
        if results_in(r) < 2 {
            Reply::calls(&[("again", "act", json!({ "steps": [1, 2] }))])
        } else {
            Reply::text("先確認了")
        }
    };
    let l = lp("auto-resume-early", vec![act.clone()], None, rule).await;
    cut_off_at_once(&l, &[]).await;
    let call = json!({ "id": "a", "name": "act", "partial": true, "args": { "steps": [1] } });
    for (kind, body) in [("tool.call", call), ("tool.started", json!({ "id": "a" }))] {
        l.db.append(ev(l.thread, Some(1), kind, &body))
            .await
            .unwrap();
    }
    assert_eq!(l.agent.resume_interrupted(0).await.unwrap(), [l.thread]);
    l.wait("turn.ended", 2).await;
    assert_eq!(act.count(), 0, "it ran a second time");
    let first = l.gw.steps()[0].clone();
    let told = format!("{:?}", first.messages);
    assert!(told.contains("可能已經執行過"), "{told}");
}
