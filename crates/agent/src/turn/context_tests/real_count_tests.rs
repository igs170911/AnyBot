//! Tests of a service that counts far more tokens than the guess: the loop and the length bar have to agree.

use anybot_provider::{Event, Request};

use super::has_summary;
use crate::looping::Estimator;
use crate::test_support::lp::{L, lp};
use crate::test_support::scripted::{Reply, is_aside, is_summary};

const WINDOW: u64 = 30_000;

/// What the service says it read: this many times the guess.
const TIMES: u64 = 3;

fn counted(mut reply: Reply, r: &Request) -> Reply {
    for e in &mut reply.events {
        if let Event::Usage { input, .. } = e {
            *input = Estimator::raw(&r.messages, &r.tools) * TIMES;
        }
    }
    reply
}

/// `n` turns of one step, `chars` said on each side; the summary is `summary` long.
async fn chat(name: &str, n: usize, chars: usize, summary: usize) -> L {
    let rule = move |r: &Request| {
        if is_aside(r) {
            return Reply::text(&"摘".repeat(summary));
        }
        counted(Reply::text(&"答".repeat(chars)), r)
    };
    let l = lp(name, vec![], None, rule).await;
    l.tune(|t| t.window = WINDOW);
    for i in 0..n {
        l.say(&format!("c{i}"), &"問".repeat(chars)).await;
        l.wait("turn.ended", i + 1).await;
        l.idle().await;
    }
    l
}

// INV-ctx-10
#[tokio::test]
async fn a_chat_the_service_counts_as_long_is_summarised_before_it_is_over_full() {
    let l = chat("ctx-real-count", 14, 400, 600).await;
    assert!(
        l.gw.requests().iter().any(is_summary),
        "no summary was asked for"
    );
    let fullest =
        l.gw.steps()
            .iter()
            .map(|r| Estimator::raw(&r.messages, &r.tools) * TIMES * 100 / WINDOW)
            .max()
            .unwrap();
    assert!(fullest < 100, "{fullest}% full");
    let bar = l.agent.context_info(l.thread).await.unwrap();
    assert!(bar.percent < 100, "{bar:?}");
}

// INV-ctx-10: a length the model has read before is no reason to give up when the summary fails.
#[tokio::test]
async fn a_length_the_service_has_read_is_sent_when_no_summary_can_be_written() {
    let l = chat("ctx-real-read", 12, 700, 20).await;
    let ends = l.bodies("turn.ended").await;
    assert_eq!(ends.len(), 12);
    let failed = ends.iter().filter(|e| e["reason"] != "done").count();
    assert_eq!(failed, 0, "{ends:?}");
}

#[tokio::test]
async fn a_few_very_long_messages_are_summed_up_too() {
    let l = chat("ctx-real-few", 3, 1_600, 600).await;
    let full: Vec<u64> =
        l.gw.steps()
            .iter()
            .map(|r| Estimator::raw(&r.messages, &r.tools) * TIMES * 100 / WINDOW)
            .collect();
    assert!(l.gw.steps().iter().any(has_summary), "{full:?}");
    assert_eq!(l.ended().await["reason"], "done");
}
