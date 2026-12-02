//! Tests of the two cards: the step limit and being stuck.

use std::time::Duration;

use anybot_provider::{Request, Role};
use serde_json::{Value, json};

use crate::Decision;
use crate::projection::{Card, Item, Status};
use crate::test_support::lp::{L, lp};
use crate::test_support::scripted::{Probe, Reply, all_text, is_aside, results_in};
use anybot_tools::ToolOutput;

/// Asks for a tool again and again with new arguments each time.
fn forever(r: &Request) -> Reply {
    Reply::calls(&[("c", "look", json!({ "n": results_in(r) }))])
}

async fn card_of(l: &L) -> Option<Card> {
    let page = l.agent.messages(l.thread, None, 50).await.unwrap();
    page.items.into_iter().find_map(|i| match i {
        Item::Bot { looped, .. } => looped.card,
        _ => None,
    })
}

// FR-loop-8
#[tokio::test]
async fn the_step_limit_pauses_and_continue_gives_another_round() {
    let l = lp("pause-limit", vec![Probe::ok("look")], None, forever).await;
    l.set("bot.max_steps", json!(2)).await;
    l.say("c1", "做").await;
    l.wait("loop.paused", 1).await;
    assert_eq!(l.gw.steps().len(), 2);
    assert_eq!(card_of(&l).await, Some(Card::Limit { steps: 2, limit: 2 }));
    assert!(l.agent.decide(l.thread, Decision::Continue));
    l.wait("loop.paused", 2).await;
    assert_eq!(l.gw.steps().len(), 4);
    assert_eq!(card_of(&l).await, Some(Card::Limit { steps: 4, limit: 4 }));
    assert!(l.agent.decide(l.thread, Decision::Stop));
    l.wait("turn.ended", 1).await;
    assert_eq!(l.ended().await["reason"], "stopped");
    assert_eq!(card_of(&l).await, None);
    assert!(
        !l.agent.decide(l.thread, Decision::Continue),
        "nothing waits any more"
    );
}

/// The same call every time; the model answers the stuck question with methods.
fn circling(r: &Request) -> Reply {
    if is_aside(r) {
        let a = json!({ "summary": "一直讀同一個檔", "tried": "讀了三次", "why": "檔案不存在",
            "methods": ["換個路徑", "問使用者", "放棄這一步"], "need": "正確的檔名" });
        return Reply::text(&a.to_string());
    }
    if all_text(r, Role::User).contains("用方法 B") {
        return Reply::text("照方法 B 做完了");
    }
    Reply::calls(&[("c", "look", json!({ "same": true }))])
}

// FR-loop-9
#[tokio::test]
async fn three_identical_calls_show_the_stuck_card_and_a_method_goes_on() {
    let probe = Probe::ok("look");
    let l = lp("pause-stuck", vec![probe.clone()], None, circling).await;
    l.say("c1", "做").await;
    l.wait("loop.paused", 1).await;
    assert_eq!(probe.count(), 3, "stuck after three identical calls");
    let Some(Card::Stuck {
        reason,
        summary,
        methods,
        need,
        ..
    }) = card_of(&l).await
    else {
        panic!("no stuck card");
    };
    assert!(reason.contains("stuck_same_call"));
    assert_eq!(
        (summary.as_str(), methods.len(), need.as_str()),
        ("一直讀同一個檔", 3, "正確的檔名")
    );
    // the analysis was asked of the model without tools
    let ask = l.gw.requests().into_iter().find(is_aside).unwrap();
    assert!(ask.tools.is_empty());
    assert!(l.agent.decide(l.thread, Decision::Method(1)));
    l.wait("turn.ended", 1).await;
    assert_eq!(l.ended().await["reason"], "done");
    assert_eq!(probe.count(), 3, "no tool ran while it waited");
    // a reminder came after the second call, before the card (#292)
    let hint = l.bodies("loop.hint").await;
    assert_eq!(hint[0]["text"], crate::words::NUDGE_SAME_CALL);
    let third = &l.gw.steps()[2];
    assert!(all_text(third, Role::User).contains("原地打轉"));
    assert_eq!(hint[1]["text"], "用方法 B：問使用者");
}

// FR-loop-9
#[tokio::test]
async fn the_same_error_three_times_is_stuck_even_with_other_arguments() {
    let bad = Probe::new("look", |_| ToolOutput::error("找不到檔案"));
    let rule = |r: &Request| {
        if is_aside(r) {
            Reply::text("{\"summary\":\"一直失敗\",\"methods\":[\"換方法\"]}")
        } else {
            forever(r)
        }
    };
    let l = lp("pause-error", vec![bad.clone()], None, rule).await;
    l.say("c1", "做").await;
    l.wait("loop.paused", 1).await;
    assert_eq!(bad.count(), 3);
    let Some(Card::Stuck { reason, .. }) = card_of(&l).await else {
        panic!("no stuck card");
    };
    assert!(reason.contains("stuck_same_error"));
    assert!(
        l.agent
            .decide(l.thread, Decision::Teach("去 ~/文件 找".into()))
    );
    l.wait("loop.resolved", 1).await;
    l.agent.stop(l.thread);
    l.wait("turn.ended", 1).await;
    let hint = l.bodies("loop.hint").await;
    assert_eq!(hint[0]["text"], crate::words::NUDGE_SAME_ERROR);
    assert!(hint[1]["text"].as_str().unwrap().contains("去 ~/文件 找"));
}

// FR-loop-20
#[tokio::test]
async fn switch_tries_the_first_method_alone_then_asks() {
    let probe = Probe::ok("look");
    let rule = |r: &Request| {
        if is_aside(r) {
            Reply::text("{\"summary\":\"打轉\",\"methods\":[\"先換路徑\",\"再問人\"]}")
        } else {
            Reply::calls(&[("c", "look", json!({ "same": true }))])
        }
    };
    let l = lp("pause-switch", vec![probe.clone()], None, rule).await;
    l.set("bot.stuck_action", json!("switch")).await;
    l.say("c1", "做").await;
    l.wait("loop.paused", 1).await;
    // the first stuck went by without a card: a method was tried by itself
    assert_eq!(l.bodies("loop.auto").await.len(), 1);
    assert_eq!(probe.count(), 6);
    assert!(all_text(&l.gw.steps().pop().unwrap(), Role::User).contains("用方法 A：先換路徑"));
    l.agent.decide(l.thread, Decision::Stop);
    l.wait("turn.ended", 1).await;
}

#[tokio::test]
async fn stop_action_ends_the_turn_when_stuck() {
    let l = lp("pause-stopact", vec![Probe::ok("look")], None, circling).await;
    l.set("bot.stuck_action", json!("stop")).await;
    l.say("c1", "做").await;
    l.wait("turn.ended", 1).await;
    let end = l.ended().await;
    assert_eq!(end["reason"], "failed");
    assert_eq!(end["error_kind"], "stuck");
    assert!(l.bodies("loop.paused").await.is_empty());
}

#[tokio::test]
async fn nobody_answering_ends_the_turn() {
    let l = lp("pause-timeout", vec![Probe::ok("look")], None, forever).await;
    *crate::agent::lock(&l.agent.inner.pause_wait) = Duration::from_millis(150);
    l.set("bot.max_steps", json!(1)).await;
    l.say("c1", "做").await;
    l.wait("turn.ended", 1).await;
    assert_eq!(l.ended().await["reason"], "stopped");
    assert_eq!(l.gw.steps().len(), 1, "it did not go on by itself");
    let page = l.agent.messages(l.thread, None, 50).await.unwrap();
    assert!(
        matches!(&page.items[1], Item::Bot { status: Status::Stopped, notes, .. } if notes.iter().any(|n| n.contains("note_nobody_answered")))
    );
}

#[test]
fn analysis_text_that_is_not_json_still_makes_a_card() {
    let a = crate::looping::parse_analysis("我不知道怎麼辦");
    assert_eq!(a.summary, "我不知道怎麼辦");
    assert!(a.methods.is_empty());
    let b: Value = serde_json::from_str("{}").unwrap();
    assert!(b.is_object());
}
