//! Tests of coming back by itself: after a failure of the service, and when a planned time comes.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use anybot_provider::{ErrorKind, Request, Role};
use anybot_store::Db;
use anybot_tools::Tool;
use serde_json::json;

use super::retry_minutes;
use crate::agent::now_ms;
use crate::test_support::lp::{L, lp};
use crate::test_support::scripted::{Probe, Reply, all_text, results_in};

const HOUR: i64 = 3_600_000;

fn the_wait() -> Arc<dyn Tool> {
    let mut all = anybot_tools::builtin_tools().into_iter();
    all.find(|t| t.name() == "wait").unwrap()
}

/// Let the conversations come back as if `ms` had gone by.
async fn later(l: &L, ms: i64) {
    l.idle().await;
    l.agent.follow_due(now_ms() + ms).await.unwrap();
}

/// The model works once, is away for `fails` calls, then answers.
fn away(fails: usize, worked: bool) -> impl Fn(&Request) -> Reply + Send + Sync + 'static {
    let n = AtomicUsize::new(0);
    move |r: &Request| {
        if worked && results_in(r) == 0 {
            return Reply::calls(&[("c", "look", json!({}))]);
        }
        if n.fetch_add(1, Ordering::SeqCst) < fails {
            return Reply::fail(ErrorKind::Unreachable);
        }
        Reply::text("做完了")
    }
}

#[test]
fn only_a_service_that_was_away_is_tried_again_and_not_for_ever() {
    assert_eq!(retry_minutes("temporary", 0, false), Some(1));
    assert_eq!(retry_minutes("unreachable", 3, false), Some(60));
    assert_eq!(retry_minutes("unreachable", 4, false), None);
    assert_eq!(retry_minutes("quota_exceeded", 0, false), Some(60));
    // a workflow waits for it: only the short ones
    assert_eq!(retry_minutes("temporary", 2, true), Some(15));
    assert_eq!(retry_minutes("temporary", 3, true), None);
    assert_eq!(retry_minutes("quota_exceeded", 0, true), None);
    for kind in ["auth_invalid", "unsupported", "no_model", "other"] {
        assert_eq!(retry_minutes(kind, 0, false), None, "{kind}");
    }
}

// INV-follow-2
#[tokio::test]
async fn a_turn_the_service_cut_off_goes_on_by_itself_without_doing_the_work_again() {
    let probe = Probe::ok("look");
    let l = lp("follow-worked", vec![probe.clone()], None, away(1, true)).await;
    l.say("c1", "做").await;
    l.wait("follow.set", 1).await;
    l.idle().await;
    assert_eq!(l.ended().await["reason"], "failed");
    let asked = l.gw.requests().len();
    l.agent.follow_due(now_ms()).await.unwrap();
    assert_eq!(
        l.gw.requests().len(),
        asked,
        "nothing is asked before the time"
    );
    later(&l, 2 * 60_000).await;
    l.wait("turn.ended", 2).await;
    assert_eq!(l.ended().await["reason"], "done");
    assert_eq!(probe.count(), 1, "what was done is not done again");
    let last = l.gw.steps().pop().unwrap();
    assert!(all_text(&last, Role::User).contains(crate::words::FOLLOW_AGAIN));
    // it is over: nothing more comes
    l.idle().await;
    assert!(l.db.pending_follows().await.unwrap().is_empty());
}

// INV-follow-2
#[tokio::test]
async fn a_service_that_stays_away_is_given_to_the_person_after_the_last_try() {
    let l = lp("follow-away", vec![], None, away(99, false)).await;
    l.say("c1", "做").await;
    for n in 1..=4 {
        l.wait("follow.set", n).await;
        assert!(l.bodies("follow.gave_up").await.is_empty());
        later(&l, 2 * HOUR).await;
        l.wait("turn.ended", n + 1).await;
    }
    l.wait("follow.gave_up", 1).await;
    later(&l, 100 * HOUR).await;
    l.idle().await;
    assert_eq!(l.bodies("turn.ended").await.len(), 5);
    // the person writes: the tries count anew
    l.say("c2", "再試").await;
    l.wait("follow.set", 5).await;
}

#[tokio::test]
async fn a_message_takes_the_place_of_the_try() {
    let l = lp("follow-said", vec![], None, away(1, false)).await;
    l.say("c1", "做").await;
    l.wait("follow.set", 1).await;
    l.idle().await;
    l.say("c2", "好了嗎").await;
    l.wait("turn.ended", 2).await;
    later(&l, HOUR).await;
    l.idle().await;
    assert_eq!(l.bodies("turn.ended").await.len(), 2);
}

#[tokio::test]
async fn a_wrong_key_is_given_to_the_person_at_once() {
    let rule = |_: &Request| Reply::fail(ErrorKind::AuthInvalid);
    let l = lp("follow-key", vec![], None, rule).await;
    l.say("c1", "做").await;
    l.wait("follow.gave_up", 1).await;
    assert!(l.bodies("follow.set").await.is_empty());
}

/// Plans to come back in an hour, with the work notes still open, until it was woken `times`.
fn planner(times: usize) -> impl Fn(&Request) -> Reply + Send + Sync + 'static {
    move |r: &Request| {
        let woken = all_text(r, Role::User).matches("【時間到】").count();
        match results_in(r) {
            n if n <= woken && woken < times => {
                Reply::calls(&[("c", "wait", json!({ "seconds": 3600 }))])
            }
            _ if woken < times => Reply::text("一小時後再告訴你結果"),
            _ => Reply::text("部署好了"),
        }
    }
}

// INV-follow-1
#[tokio::test]
async fn a_planned_look_ends_the_turn_and_costs_nothing_until_its_time_comes() {
    let l = lp("follow-plan", vec![the_wait()], None, planner(1)).await;
    l.say("c1", "盯著部署").await;
    l.wait("turn.ended", 1).await;
    l.idle().await;
    assert_eq!(l.gw.steps().len(), 2, "it was not told to go on");
    later(&l, 30 * 60_000).await;
    assert_eq!(l.gw.steps().len(), 2, "half the time: nothing asked");
    later(&l, HOUR + 60_000).await;
    l.wait("turn.ended", 2).await;
    let texts = l.bodies("text.done").await;
    assert_eq!(texts.last().unwrap()["text"], "部署好了");
}

#[tokio::test]
async fn a_bot_nobody_answers_stops_planning_after_the_limit() {
    let l = lp("follow-limit", vec![the_wait()], None, planner(99)).await;
    l.say("c1", "盯著").await;
    let max = anybot_core::limits::FOLLOW_MAX_CHECKS;
    for n in 1..=max {
        l.wait("turn.ended", n).await;
        later(&l, 2 * HOUR).await;
    }
    l.wait("turn.ended", max + 1).await;
    l.idle().await;
    assert_eq!(l.bodies("follow.set").await.len(), max);
    let refused = l.bodies("tool.finished").await.pop().unwrap();
    assert_eq!(refused["outcome"], "failed");
}

async fn nothing_open(db: &Db) {
    for _ in 0..400 {
        if db.pending_follows().await.unwrap().is_empty() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    unreachable!("it would still come back");
}

#[tokio::test]
async fn stopping_an_idle_conversation_calls_the_look_off() {
    let l = lp("follow-stop", vec![the_wait()], None, planner(1)).await;
    l.say("c1", "盯著部署").await;
    l.wait("turn.ended", 1).await;
    l.idle().await;
    assert!(!l.agent.stop(l.thread));
    nothing_open(&l.db).await;
}

// a workflow's card waits for the try instead of failing
#[tokio::test]
async fn the_end_of_a_turn_that_is_tried_again_is_the_end_of_the_try() {
    let l = lp("follow-end", vec![], None, away(1, false)).await;
    l.say("c1", "做").await;
    l.wait("follow.set", 1).await;
    let agent = l.agent.clone();
    let thread = l.thread;
    let end = tokio::spawn(async move { agent.turn_end(thread).await.unwrap() });
    later(&l, HOUR).await;
    let got = tokio::time::timeout(Duration::from_secs(20), end).await;
    assert_eq!(got.unwrap().unwrap(), crate::TurnEnd::Done("做完了".into()));
}
