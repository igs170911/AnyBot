//! A turn is not ended by a count of calls, a clock or a token total nobody can see:
//! the only limit that stops it to ask is the step limit (INV-turn-4).

use std::time::Duration;

use anybot_provider::{Event, Request};
use serde_json::json;

use crate::test_support::lp::lp;
use crate::test_support::scripted::{Probe, Reply, results_in};

/// Asks for the tool `n` times, then answers.
fn working(n: usize) -> impl Fn(&Request) -> Reply + Send + Sync + 'static {
    move |r| {
        if results_in(r) < n {
            Reply::calls(&[("c", "look", json!({ "n": results_in(r) }))])
        } else {
            Reply::text("都做完了")
        }
    }
}

// INV-turn-4
#[tokio::test]
async fn a_task_of_forty_five_steps_is_done_not_cut_at_forty() {
    let l = lp("budget-steps", vec![Probe::ok("look")], None, working(45)).await;
    l.say("c1", "做").await;
    l.wait("turn.ended", 1).await;
    assert_eq!(l.ended().await["reason"], "done");
    assert_eq!(l.gw.steps().len(), 46);
}

// INV-turn-4
#[tokio::test(start_paused = true)]
async fn a_tool_that_takes_eleven_minutes_does_not_end_the_turn_afterwards() {
    let slow = Probe::slow("look", Duration::from_secs(11 * 60));
    let l = lp("budget-time", vec![slow], None, working(1)).await;
    l.say("c1", "做").await;
    // the clock is paused: it jumps ahead while everything waits for the tool
    for _ in 0..3600 {
        if l.kinds().await.iter().any(|k| k == "turn.ended") {
            break;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    assert_eq!(l.ended().await["reason"], "done");
    assert_eq!(l.gw.steps().len(), 2);
}

// INV-turn-4
#[tokio::test]
async fn a_turn_that_reads_more_than_two_million_tokens_is_still_done() {
    let rule = |r: &Request| {
        let mut reply = working(4)(r);
        // each call reports a million tokens read
        reply.events.insert(
            0,
            Event::Usage {
                input: 1_000_000,
                output: 10,
                cache_read: 0,
                cache_write: 0,
            },
        );
        reply
    };
    let l = lp("budget-tokens", vec![Probe::ok("look")], None, rule).await;
    l.say("c1", "做").await;
    l.wait("turn.ended", 1).await;
    assert_eq!(l.ended().await["reason"], "done");
    assert_eq!(l.gw.steps().len(), 5);
}
