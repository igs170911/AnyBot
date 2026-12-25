//! Tests of the two cards: the step limit and being stuck.

use std::time::Duration;

use anybot_provider::{ErrorKind, Request, Role};
use serde_json::{Value, json};

use crate::Decision;
use crate::looping::Estimator;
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

// FR-loop-8: what the person writes while the step limit's card waits is read by the round that follows, once.
#[tokio::test]
async fn words_written_at_the_step_limit_are_read_when_it_goes_on() {
    let rule = |r: &Request| match results_in(r) {
        n @ 0..3 => Reply::calls(&[("c", "look", json!({ "n": n }))]),
        _ => Reply::text("好"),
    };
    let l = lp("pause-limit-said", vec![Probe::ok("look")], None, rule).await;
    l.set("bot.max_steps", json!(2)).await;
    l.say("c1", "做").await;
    l.wait("loop.paused", 1).await;
    l.say("c2", "改用藍色").await;
    l.wait("turn.ended", 1).await;
    l.idle().await;
    let read = |r: &Request| all_text(r, Role::User).matches("改用藍色").count();
    let steps = l.gw.steps();
    assert_eq!(read(&steps[2]), 1, "{:?}", steps[2].messages.last());
    l.say("c3", "謝謝").await;
    l.wait("turn.ended", 2).await;
    assert_eq!(read(l.gw.steps().last().unwrap()), 1);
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
    // three ran, then 「換方法」, the fourth same call was refused, then the card (#564)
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
    // INV-ctx-8: the analysis is one more message after the last step, everything before it the same
    let ask = l.gw.requests().into_iter().find(is_aside).unwrap();
    let step = l.gw.steps().pop().unwrap();
    assert!(!ask.tools.is_empty());
    assert_eq!(ask.tools, step.tools);
    assert_eq!((ask.session, ask.thinking), (step.session, step.thinking));
    assert_eq!(ask.messages[..step.messages.len()], step.messages[..]);
    assert!(l.agent.decide(l.thread, Decision::Method(1)));
    l.wait("turn.ended", 1).await;
    assert_eq!(l.ended().await["reason"], "done");
    assert_eq!(probe.count(), 3, "no tool ran while it waited");
    // a reminder came after the second call, before the card (#292)
    let hint = l.bodies("loop.hint").await;
    assert_eq!(hint[0]["text"], crate::words::NUDGE_SAME_CALL);
    let third = &l.gw.steps()[2];
    assert!(all_text(third, Role::User).contains("原地打轉"));
    assert_eq!(hint[1]["text"], crate::words::STUCK_CHANGE);
    let refused = l.bodies("tool.finished").await;
    assert_eq!(refused[3]["text"], crate::words::REPEAT_REFUSED);
    assert_eq!(hint[2]["text"], "用方法 B：問使用者");
}

/// Tokens of `ask` that are not the beginning it shares with `before`: tools come first in what a
/// service reads, so with other tools nothing is shared.
fn uncached(before: &Request, ask: &Request) -> u64 {
    if ask.tools != before.tools {
        return Estimator::raw(&ask.messages, &ask.tools);
    }
    let pairs = before.messages.iter().zip(&ask.messages);
    let same = pairs.take_while(|(a, b)| a == b).count();
    Estimator::raw(&ask.messages[same..], &[])
}

// INV-ctx-8
#[tokio::test]
async fn being_stuck_after_long_work_does_not_send_the_work_again() {
    let rule = |r: &Request| match results_in(r) {
        n @ 0..10 if !is_aside(r) => Reply::calls(&[("c", "look", json!({ "n": n }))]),
        _ => circling(r),
    };
    let long = Probe::new("look", |_| ToolOutput::ok("字".repeat(1000)));
    let l = lp("pause-stuck-long", vec![long], None, rule).await;
    l.say("c1", "做").await;
    l.wait("loop.paused", 1).await;
    let ask = l.gw.requests().into_iter().find(is_aside).unwrap();
    let n = uncached(&l.gw.steps().pop().unwrap(), &ask);
    let all = Estimator::raw(&ask.messages, &ask.tools);
    assert!(all > 10_000 && n < 400, "{n} of {all} tokens sent again");
}

// FR-loop-9
#[tokio::test]
async fn an_analysis_that_brings_none_is_asked_again_without_tools() {
    let first = |i| match i {
        0 => Reply::calls(&[("x", "look", json!({ "same": true }))]),
        1 => Reply::text("我再看一次檔案"),
        2 => Reply::text(r#"{"same": true}"#),
        _ => Reply::fail(ErrorKind::ContextTooLong),
    };
    for i in 0..4 {
        let rule = move |r: &Request| {
            if is_aside(r) && !r.tools.is_empty() {
                return first(i);
            }
            circling(r)
        };
        let probe = Probe::ok("look");
        let l = lp(&format!("pause-none-{i}"), vec![probe.clone()], None, rule).await;
        l.say("c1", "做").await;
        l.wait("loop.paused", 1).await;
        assert_eq!(probe.count(), 3, "the call of the analysis does not run");
        let requests = l.gw.requests();
        let asks = requests.iter().filter(|r| is_aside(r));
        let bare: Vec<bool> = asks.map(|r| r.tools.is_empty()).collect();
        assert_eq!(bare, [false, true]);
        let Some(Card::Stuck { summary, .. }) = card_of(&l).await else {
            panic!("no stuck card");
        };
        assert_eq!(summary, "一直讀同一個檔");
    }
}

// FR-loop-9
#[tokio::test]
async fn the_same_error_three_times_is_stuck_even_with_other_arguments() {
    let bad = Probe::new("look", |_| ToolOutput::error("找不到檔案"));
    let rule = |r: &Request| {
        if is_aside(r) {
            Reply::text("{\"summary\":\"一直失敗\",\"methods\":[\"換方法\"],\"need\":\"路徑\"}")
        } else {
            forever(r)
        }
    };
    let l = lp("pause-error", vec![bad.clone()], None, rule).await;
    l.say("c1", "做").await;
    l.wait("loop.paused", 1).await;
    // three errors: 「換方法」 first; the fourth error too: the card (#564)
    assert_eq!(bad.count(), 4);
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
    let expected = crate::words::stuck_errors_change(
        &vec!["look: 找不到檔案".to_owned(); 3],
        Some(anybot_core::tool_error::ToolErrorKind::NotFound),
    );
    assert_eq!(hint[1]["text"], expected);
    assert!(hint[2]["text"].as_str().unwrap().contains("去 ~/文件 找"));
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

/// Goes round in circles until it was told `ways` of its own ideas; it needs nothing of the person.
fn helps_itself(ways: usize) -> impl Fn(&Request) -> Reply + Send + Sync + 'static {
    move |r: &Request| {
        if is_aside(r) {
            return Reply::text(r#"{"summary":"一直失敗","methods":["改用搜尋"],"need":""}"#);
        }
        if all_text(r, Role::User)
            .matches("用方法 A：改用搜尋")
            .count()
            >= ways
        {
            return Reply::text("找到了");
        }
        Reply::calls(&[("c", "look", json!({ "same": true }))])
    }
}

// INV-turn-8
#[tokio::test]
async fn a_stuck_bot_that_needs_nothing_tries_its_own_idea_before_asking() {
    let l = lp("pause-own", vec![Probe::ok("look")], None, helps_itself(1)).await;
    l.say("c1", "找檔案").await;
    l.wait("turn.ended", 1).await;
    assert_eq!(l.ended().await["reason"], "done");
    assert!(l.bodies("loop.paused").await.is_empty(), "no card");
    let note = l.bodies("turn.note").await;
    assert!(note[0]["text"].as_str().unwrap().contains("改用搜尋"));
}

// INV-turn-8
#[tokio::test]
async fn a_card_nobody_answers_lets_it_try_once_more_and_then_ends() {
    for (ways, cards, reason) in [(2, 1, "done"), (9, 2, "stopped")] {
        let name = format!("pause-own-late-{ways}");
        let l = lp(&name, vec![Probe::ok("look")], None, helps_itself(ways)).await;
        *crate::agent::lock(&l.agent.inner.pause_wait) = Duration::from_millis(150);
        l.say("c1", "找檔案").await;
        l.wait("turn.ended", 1).await;
        assert_eq!(l.ended().await["reason"], reason);
        assert_eq!(l.bodies("loop.paused").await.len(), cards);
        let notes = l.bodies("turn.note").await;
        let own = notes.iter().filter(|n| n.to_string().contains("own_way"));
        assert_eq!(own.count(), 2);
    }
}

#[test]
fn analysis_text_that_is_not_json_still_makes_a_card() {
    let a = crate::looping::parse_analysis("我不知道怎麼辦");
    assert_eq!(a.summary, "我不知道怎麼辦");
    assert!(a.methods.is_empty());
    let b: Value = serde_json::from_str("{}").unwrap();
    assert!(b.is_object());
}
