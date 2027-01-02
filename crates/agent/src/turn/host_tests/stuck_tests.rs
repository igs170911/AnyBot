//! When an external agent is stuck: what it wrote in one message is one try, and the person is asked only after it had
//! the chance to read that it is to change its way.

use serde_json::json;

use super::{agent_does, log};
use crate::Decision;
use crate::test_support::lp::lp;
use crate::test_support::scripted::{Ask, Probe};
use anybot_tools::ToolOutput;

/// Longer than any pause between the calls of one message.
const THINKS: Ask = Ask::Think(600);

// FR-loop-19 INV-turn-11
#[tokio::test]
async fn an_agent_repeating_the_same_call_is_stuck() {
    let look = Probe::ok("look");
    let same = || Ask::Tool("look", json!({ "n": 1 }));
    // six at once, and again after it read that this is no way
    let mut asks: Vec<Ask> = (0..6).map(|_| same()).collect();
    asks.extend([THINKS, same(), same()]);
    let l = lp("host-stuck", vec![look.clone()], None, agent_does(asks)).await;
    l.say("c1", "go").await;
    l.wait("loop.paused", 1).await;
    assert_eq!(l.bodies("loop.paused").await[0]["kind"], "stuck");
    assert_eq!(look.count(), 3, "the third same call is the last");
    assert_eq!(log(&l).iter().filter(|a| *a == "thought").count(), 1);
    assert!(l.agent.decide(l.thread, Decision::Stop));
    l.wait("turn.ended", 1).await;
    assert_eq!(l.ended().await["reason"], "stopped");
}

// INV-turn-11: 12-31, five calls sent at once failed over one wrong parameter, and a run with an hour and a half left
// stopped to ask the person
#[tokio::test]
async fn calls_sent_at_once_that_all_fail_do_not_stop_the_run() {
    let act = Probe::new("act", |a| {
        let n = a["n"].as_i64().unwrap_or(0);
        if n < 10 {
            ToolOutput::error(format!("no {n}"))
        } else {
            ToolOutput::ok("done")
        }
    });
    let call = |n: i64| Ask::Tool("act", json!({ "n": n }));
    let mut asks: Vec<Ask> = (0..7).map(call).collect();
    asks.extend([THINKS, call(7), THINKS, call(10), call(11)]);
    let l = lp("host-at-once", vec![act.clone()], None, agent_does(asks)).await;
    l.say("c1", "go").await;
    l.wait("turn.ended", 1).await;
    assert_eq!(l.ended().await["reason"], "done");
    assert_eq!(act.count(), 10);
    assert!(l.bodies("loop.paused").await.is_empty());
}
