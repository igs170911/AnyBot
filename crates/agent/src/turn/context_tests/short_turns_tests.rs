//! Tests of the length of a conversation of many short turns: chatting, where no turn has more than a step.

use std::time::Duration;

use anybot_provider::Request;

use super::{MARK, has_summary};
use crate::looping::Estimator;
use crate::test_support::lp::{L, lp};
use crate::test_support::scripted::{Reply, is_aside, is_summary};

const WINDOW: u64 = 12_000;

/// A chat of `n` turns, each a long message and a long answer, whose summary takes `takes` to write.
async fn chat(name: &str, n: usize, takes: Duration) -> L {
    let rule = move |r: &Request| {
        if is_aside(r) {
            Reply::summary("目標：聊天").after(takes)
        } else {
            Reply::text(&"答".repeat(400))
        }
    };
    let l = lp(name, vec![], None, rule).await;
    l.tune(|t| {
        t.window = WINDOW;
        t.keep = 2;
    });
    for i in 0..n {
        l.say(&format!("c{i}"), &format!("【{i}】{}", "問".repeat(400)))
            .await;
        l.wait("turn.ended", i + 1).await;
        l.idle().await;
    }
    l
}

fn percent(r: &Request) -> u64 {
    Estimator::raw(&r.messages, &r.tools) * 100 / WINDOW
}

// INV-ctx-5
#[tokio::test]
async fn a_chat_of_short_turns_is_summarised_in_the_background_before_it_is_full() {
    let l = chat("ctx-chat", 14, Duration::from_millis(150)).await;
    let all = l.gw.requests();
    let asked = all
        .iter()
        .position(is_summary)
        .expect("no summary was asked for");
    let answered: Vec<&Request> = all[asked..].iter().filter(|r| !is_aside(r)).collect();
    assert!(
        !has_summary(answered[0]),
        "the turn that began the summary waited for it"
    );
    assert!(
        answered.iter().any(|r| has_summary(r)),
        "never used: {MARK}"
    );
    let fullest = l.gw.steps().iter().map(percent).max().unwrap();
    assert!(fullest < 85, "{fullest}% full");
}

// INV-ctx-5: a summary longer in the writing than its turn is used by a later one, not begun again by each.
#[tokio::test]
async fn a_summary_that_outlives_its_turn_is_not_begun_again() {
    let l = chat("ctx-chat-slow", 11, Duration::from_secs(20)).await;
    let asked = l.gw.requests().iter().filter(|r| is_summary(r)).count();
    assert_eq!(asked, 1);
}
