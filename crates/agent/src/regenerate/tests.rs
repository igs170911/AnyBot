//! Tests of regenerating and resending.

use anybot_provider::{ErrorKind, Part, Request, Role};
use serde_json::json;

use crate::projection::{Item, Status};
use crate::test_support::lp::lp;
use crate::test_support::scripted::{Probe, Reply, all_text, results_in};
use crate::test_support::{Setup, Step, setup, wait_for};
use crate::{Error, SendMode};

async fn say(s: &Setup, id: &str, text: &str) {
    s.agent
        .send(s.thread, id.into(), text.into(), SendMode::Queue)
        .await
        .unwrap();
}

async fn items(s: &Setup) -> Vec<Item> {
    s.agent.messages(s.thread, None, 50).await.unwrap().items
}

// FR-chat-19
#[tokio::test]
async fn regenerate_runs_new_turn_and_keeps_old() {
    let s = setup("regen-keep", 1).await;
    s.fake.script(1, vec![Step::Text("舊"), Step::Done]);
    say(&s, "c1", "問").await;
    wait_for(&s.db, s.thread, "turn.ended", 1).await;
    s.fake.script(1, vec![Step::Text("新"), Step::Done]);
    s.agent.regenerate(s.thread).await.unwrap();
    wait_for(&s.db, s.thread, "turn.ended", 2).await;
    let list = items(&s).await;
    assert_eq!(list.len(), 2);
    match &list[1] {
        Item::Bot { text, versions, .. } => {
            assert_eq!(text, "新");
            assert_eq!(versions.len(), 1);
            assert!(matches!(&versions[0], Item::Bot { text, .. } if text == "舊"));
        }
        other => unreachable!("{other:?}"),
    }
    // the model of the second call never saw the old answer
    let calls = s.fake.calls();
    assert_eq!(calls[1].1.messages.len(), 2);
    // a second regenerate stacks: three versions
    s.agent.regenerate(s.thread).await.unwrap();
    wait_for(&s.db, s.thread, "turn.ended", 3).await;
    match &items(&s).await[1] {
        Item::Bot { versions, .. } => assert_eq!(versions.len(), 2),
        other => unreachable!("{other:?}"),
    }
}

#[tokio::test]
async fn regenerate_after_failure_drops_the_empty_failure() {
    let s = setup("regen-fail", 1).await;
    s.fake.script(1, vec![Step::Fail(ErrorKind::Other)]);
    say(&s, "c1", "問").await;
    wait_for(&s.db, s.thread, "turn.ended", 1).await;
    assert!(matches!(
        items(&s).await[1],
        Item::Bot {
            status: Status::Failed,
            ..
        }
    ));
    s.fake.script(1, vec![Step::Text("好了"), Step::Done]);
    s.agent.regenerate(s.thread).await.unwrap();
    wait_for(&s.db, s.thread, "turn.ended", 2).await;
    match &items(&s).await[1] {
        Item::Bot {
            text,
            versions,
            status,
            ..
        } => {
            assert_eq!(text, "好了");
            assert_eq!(*status, Status::Done);
            assert!(versions.is_empty());
        }
        other => unreachable!("{other:?}"),
    }
}

#[tokio::test]
async fn regenerate_rejected_when_busy_or_not_last() {
    let s = setup("regen-reject", 1).await;
    // nothing to regenerate yet
    assert!(matches!(
        s.agent.regenerate(s.thread).await,
        Err(Error::Invalid { .. })
    ));
    s.fake.script(1, vec![Step::Text("半"), Step::Hang]);
    say(&s, "c1", "問").await;
    wait_for(&s.db, s.thread, "turn.started", 1).await;
    assert!(matches!(
        s.agent.regenerate(s.thread).await,
        Err(Error::Busy)
    ));
    s.agent.stop(s.thread);
    wait_for(&s.db, s.thread, "turn.ended", 1).await;
    // a stopped answer can be regenerated once the thread is free again
    s.fake.script(1, vec![Step::Text("全"), Step::Done]);
    let mut tries = 0;
    while matches!(s.agent.regenerate(s.thread).await, Err(Error::Busy)) && tries < 100 {
        tries += 1;
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert!(tries < 100, "the thread stayed busy after stopping");
    wait_for(&s.db, s.thread, "turn.ended", 2).await;
    match &items(&s).await[1] {
        Item::Bot { versions, .. } => assert_eq!(versions.len(), 1),
        other => unreachable!("{other:?}"),
    }
    // a message after the answer: the answer is no longer the last one
    s.db.append(crate::test_support::ev(
        s.thread,
        None,
        "chat.user",
        &serde_json::json!({ "text": "又問" }),
    ))
    .await
    .unwrap();
    assert!(matches!(
        s.agent.regenerate(s.thread).await,
        Err(Error::Invalid { .. })
    ));
}

// FR-chat-20
#[tokio::test]
async fn resend_runs_turn_without_new_message() {
    let s = setup("resend", 1).await;
    s.db.append(crate::test_support::ev(
        s.thread,
        None,
        "chat.user",
        &serde_json::json!({ "text": "沒人回" }),
    ))
    .await
    .unwrap();
    s.fake.script(1, vec![Step::Text("來了"), Step::Done]);
    s.agent.resend(s.thread).await.unwrap();
    wait_for(&s.db, s.thread, "turn.ended", 1).await;
    let list = items(&s).await;
    assert_eq!(list.len(), 2);
    assert!(matches!(&list[1], Item::Bot { text, .. } if text == "來了"));
    // it now has a reply, so a second resend is refused
    assert!(matches!(
        s.agent.resend(s.thread).await,
        Err(Error::Invalid { .. })
    ));
}

// What is said while a turn works (or as the answer to its card) comes after that turn's row
// in the chat; the turn read it, so it is not a message without a reply.
#[tokio::test]
async fn a_message_said_while_a_turn_worked_is_not_one_without_a_reply() {
    let s = setup("resend-meanwhile", 1).await;
    s.fake.script(1, vec![Step::Text("先問你"), Step::Done]);
    say(&s, "c1", "問").await;
    wait_for(&s.db, s.thread, "turn.ended", 1).await;
    s.db.append(crate::test_support::ev(
        s.thread,
        None,
        "chat.user",
        &json!({ "text": "選第一個", "interjected": true }),
    ))
    .await
    .unwrap();
    assert!(matches!(
        s.agent.resend(s.thread).await,
        Err(Error::Invalid { .. })
    ));
    s.fake.script(1, vec![Step::Text("新的"), Step::Done]);
    s.agent.regenerate(s.thread).await.unwrap();
    wait_for(&s.db, s.thread, "turn.ended", 2).await;
    let list = items(&s).await;
    assert!(
        list.iter()
            .any(|i| matches!(i, Item::Bot { text, .. } if text == "新的"))
    );
}

#[tokio::test]
async fn resting_the_main_model_makes_the_rerun_start_with_the_fallback() {
    let s = setup("regen-rest", 2).await;
    let mut models = s.db.get_bot_models(s.bot).await.unwrap();
    models.push(anybot_store::BotModel {
        rank: 1,
        provider_id: 2,
        model: "m1".into(),
        thinking: "auto".into(),
    });
    s.db.set_bot_models(s.bot, models).await.unwrap();
    s.fake.script(1, vec![Step::Text("主"), Step::Done]);
    say(&s, "c1", "問").await;
    wait_for(&s.db, s.thread, "turn.ended", 1).await;
    s.fake.script(2, vec![Step::Text("備"), Step::Done]);
    s.agent.rest_main_model(s.thread).await.unwrap();
    s.agent.regenerate(s.thread).await.unwrap();
    wait_for(&s.db, s.thread, "turn.ended", 2).await;
    let calls = s.fake.calls();
    assert_eq!(calls.len(), 2);
    assert_eq!(calls[1].0, 2);
}

/// Whether anything of a tool, called or answered, is in what the model reads.
fn has_tools(r: &Request) -> bool {
    r.messages
        .iter()
        .flat_map(|m| &m.content)
        .any(|p| matches!(p, Part::ToolUse { .. } | Part::ToolResult { .. }))
}

// FR-chat-19: every step of the new answer reads the same conversation, without the tools the old answer used.
#[tokio::test]
async fn a_new_answer_reads_nothing_of_the_tools_the_old_one_used() {
    let rule = |r: &Request| match results_in(r) {
        0 => Reply::calls(&[("c", "look", json!({}))]).with_text("我先看看"),
        _ => Reply::text("答完了"),
    };
    let l = lp("regen-tools", vec![Probe::ok("look")], None, rule).await;
    l.say("c1", "問").await;
    l.wait("turn.ended", 1).await;
    l.idle().await;
    let old = l.gw.steps().len();
    l.agent.regenerate(l.thread).await.unwrap();
    l.wait("turn.ended", 2).await;
    let steps = l.gw.steps().split_off(old);
    assert!(!has_tools(&steps[0]), "{:?}", steps[0].messages);
    assert!(!all_text(&steps[0], Role::Assistant).contains("我先看看"));
    assert_eq!(steps.len(), 2, "it looked for itself and answered");
    assert_eq!(results_in(&steps[1]), 1);
}
