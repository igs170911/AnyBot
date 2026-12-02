//! Tests of `activity_search`: what it lists, how it limits and that it stays on its own Bot.

use anybot_store::NewEvent;
use serde_json::{Value, json};

use super::int_arg;
use crate::tests::rig::{Rig, rig};
use crate::words;

fn say(bot: i64, thread: i64, kind: &str, body: &Value) -> NewEvent {
    let mut e = NewEvent::new(kind, "bot", body.to_string());
    e.bot_id = Some(bot);
    e.thread_id = Some(thread);
    e.turn_id = Some(1);
    e
}

/// One finished task of `bot` in `thread` that asked `text` and ran `commands` shell steps.
async fn task(r: &Rig, bot: i64, thread: i64, text: &str, commands: usize) {
    let put = |e: NewEvent| async { r.db.append(e).await.unwrap() };
    put(say(bot, thread, "chat.user", &json!({ "text": text }))).await;
    put(say(bot, thread, "turn.started", &json!({}))).await;
    for n in 0..commands {
        let call = json!({ "id": n.to_string(), "name": "shell", "kind": "run",
            "args": { "command": format!("step-{n}") } });
        put(say(bot, thread, "tool.call", &call)).await;
        let done = json!({ "id": n.to_string(), "outcome": "done", "text": "ok" });
        put(say(bot, thread, "tool.finished", &done)).await;
    }
    put(say(bot, thread, "turn.ended", &json!({ "reason": "done" }))).await;
}

async fn search(r: &Rig, args: Value) -> String {
    let o = r.call("activity_search", args).await;
    assert!(!o.is_error, "{}", o.text);
    o.text
}

#[test]
fn a_number_argument_is_clamped_between_one_and_the_maximum() {
    assert_eq!(int_arg(&json!({}), "days", 7, 100), 7);
    assert_eq!(int_arg(&json!({"days": 0}), "days", 7, 100), 1);
    assert_eq!(int_arg(&json!({"days": -5}), "days", 7, 100), 1);
    assert_eq!(int_arg(&json!({"days": 5000}), "days", 7, 100), 100);
    assert_eq!(int_arg(&json!({"days": "x"}), "days", 7, 100), 7);
}

#[tokio::test]
async fn a_bot_without_tasks_is_told_there_are_none() {
    let r = rig("act-none").await;
    assert_eq!(search(&r, json!({})).await, words::NO_ACTIVITY);
}

#[tokio::test]
async fn a_task_is_listed_with_its_counts_and_steps() {
    let r = rig("act-one").await;
    task(&r, r.bot, 900, "build the site", 2).await;
    let text = search(&r, json!({})).await;
    assert!(text.contains("「build the site」"), "{text}");
    assert!(text.contains("看了 0、改了 0、執行了 2"), "{text}");
    assert!(text.contains("    run shell step-0 (done)"), "{text}");
    assert!(text.contains("    run shell step-1 (done)"), "{text}");
}

#[tokio::test]
async fn only_the_first_steps_of_a_task_are_listed() {
    let r = rig("act-steps").await;
    task(&r, r.bot, 900, "many steps", 9).await;
    let text = search(&r, json!({})).await;
    assert!(
        text.contains("step-5") && !text.contains("step-6"),
        "{text}"
    );
}

#[tokio::test]
async fn the_limit_keeps_the_number_of_tasks_down() {
    let r = rig("act-limit").await;
    task(&r, r.bot, 900, "first job", 0).await;
    task(&r, r.bot, 901, "second job", 0).await;
    let both = search(&r, json!({})).await;
    assert_eq!(both.matches("任務 #").count(), 2, "{both}");
    let one = search(&r, json!({"limit": 1})).await;
    assert_eq!(one.matches("任務 #").count(), 1, "{one}");
}

#[tokio::test]
async fn the_query_picks_the_tasks_whose_request_has_the_text() {
    let r = rig("act-query").await;
    task(&r, r.bot, 900, "fix the printer", 0).await;
    task(&r, r.bot, 901, "water the plants", 0).await;
    let text = search(&r, json!({"query": "printer"})).await;
    assert!(
        text.contains("fix the printer") && !text.contains("plants"),
        "{text}"
    );
}

// FR-act-17
#[tokio::test]
async fn another_bots_tasks_are_never_listed() {
    let r = rig("act-other").await;
    task(&r, r.bot + 100, 950, "someone else's plan", 1).await;
    assert_eq!(search(&r, json!({})).await, words::NO_ACTIVITY);
}
