//! Tests of an answer cut at the output limit going on by itself (#292).

use anybot_provider::{DoneReason, Event, Request, Role};

use crate::projection::Item;
use crate::test_support::lp::lp;
use crate::test_support::scripted::{Reply, all_text};

/// Words that stop at the output limit.
fn cut(t: &str) -> Reply {
    let mut r = Reply::text(t);
    if let Some(Event::Done { reason }) = r.events.last_mut() {
        *reason = DoneReason::Length;
    }
    r
}

#[tokio::test]
async fn a_cut_answer_goes_on_where_it_stopped() {
    let rule = |r: &Request| {
        if all_text(r, Role::User).contains("截斷") {
            Reply::text("後半。")
        } else {
            cut("前半")
        }
    };
    let l = lp("cut-on", Vec::new(), None, rule).await;
    l.say("c1", "寫長文").await;
    l.wait("turn.ended", 1).await;
    assert_eq!(l.ended().await["reason"], "done");
    let steps = l.gw.steps();
    assert_eq!(steps.len(), 2);
    assert!(all_text(&steps[1], Role::Assistant).contains("前半"));
    // the answer reads as one piece, without a new paragraph in the middle
    let page = l.agent.messages(l.thread, None, 50).await.unwrap();
    assert!(
        matches!(&page.items[1], Item::Bot { text, .. } if text == "前半後半。"),
        "{:?}",
        page.items[1]
    );
}

#[tokio::test]
async fn going_on_after_a_cut_stops_after_three_times() {
    let l = lp("cut-cap", Vec::new(), None, |_: &Request| cut("又")).await;
    l.say("c1", "寫").await;
    l.wait("turn.ended", 1).await;
    assert_eq!(l.gw.steps().len(), 4, "the first answer and three more");
    assert_eq!(l.ended().await["reason"], "done");
}
