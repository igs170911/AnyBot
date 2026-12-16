//! Tests of the loop as a state machine: what each phase writes and where it goes next.

use std::time::Duration;

use anybot_provider::{ErrorKind, Part, Request};
use serde_json::{Value, json};

use crate::Decision;
use crate::test_support::lp::lp;
use crate::test_support::scripted::{Probe, Reply, results_in};
use crate::test_support::{Setup, kinds, setup, wait_for, wait_idle};

async fn say_and_wait(s: &Setup, text: &str) {
    s.agent
        .send(s.thread, "c1".into(), text.into(), crate::SendMode::Queue)
        .await
        .unwrap();
    wait_for(&s.db, s.thread, "turn.ended", 1).await;
    wait_idle(s).await;
}

/// The step prompts a turn logged, as bodies (they are kept out of the chat's own reading).
async fn prompts_of(l: &crate::test_support::lp::L) -> Vec<Value> {
    let events =
        l.db.thread_events_of_kind(l.thread, "step.prompt", 0, u64::MAX)
            .await
            .unwrap();
    events
        .iter()
        .map(|e| serde_json::from_str(&e.data.body).unwrap())
        .collect()
}

async fn ended(s: &Setup) -> Value {
    let events = s.db.thread_history(s.thread).await.unwrap();
    let e = events
        .iter()
        .rfind(|e| e.data.kind == "turn.ended")
        .unwrap();
    serde_json::from_str(&e.data.body).unwrap()
}

#[tokio::test]
async fn a_bot_with_no_model_starts_a_turn_and_ends_it_failed_for_that_reason() {
    let s = setup("machine-nomodel", 0).await;
    say_and_wait(&s, "hi").await;
    let mut k = kinds(&s.db, s.thread).await;
    k.retain(|k| k != "memory.carried");
    assert_eq!(&k[..2], ["chat.user", "turn.started"]);
    let body = ended(&s).await;
    assert_eq!(body["reason"], "failed");
    assert_eq!(body["error_kind"], "no_model", "{body}");
    let prompts =
        s.db.thread_events_of_kind(s.thread, "step.prompt", 0, u64::MAX)
            .await
            .unwrap();
    assert!(prompts.is_empty(), "no step was made");
}

#[tokio::test]
async fn turn_started_names_the_model_that_begins() {
    let s = setup("machine-started", 1).await;
    say_and_wait(&s, "hi").await;
    let events = s.db.thread_history(s.thread).await.unwrap();
    let started = events
        .iter()
        .find(|e| e.data.kind == "turn.started")
        .unwrap();
    let body: Value = serde_json::from_str(&started.data.body).unwrap();
    assert_eq!(body["model"], "m0");
    assert!(body["provider_id"].is_i64());
}

// NFR-loop-6
#[tokio::test]
async fn each_step_logs_its_prompt_with_the_step_number_model_tools_and_an_estimate() {
    let rule = |r: &Request| match results_in(r) {
        0 => Reply::calls(&[("c1", "look", json!({}))]),
        _ => Reply::text("好"),
    };
    let l = lp("machine-prompt", vec![Probe::ok("look")], None, rule).await;
    l.say("c1", "看").await;
    l.wait("turn.ended", 1).await;
    let prompts = prompts_of(&l).await;
    assert_eq!(prompts.len(), 2);
    assert_eq!(
        (prompts[0]["step"].as_u64(), prompts[1]["step"].as_u64()),
        (Some(1), Some(2))
    );
    assert_eq!(prompts[0]["model"], "m0");
    assert_eq!(prompts[0]["tools"], json!(["look"]));
    assert!(prompts[0]["est_tokens"].as_u64().unwrap() > 0);
    assert!(
        prompts[0].get("after").is_none(),
        "the first prompt is written whole"
    );
    let n = prompts[0]["messages"].as_array().unwrap().len();
    assert_eq!(
        prompts[1]["after"],
        json!({"step": 1, "len": n}),
        "the next one only adds"
    );
    assert_eq!(
        prompts[1]["messages"].as_array().unwrap().len(),
        2,
        "the model's calls and the results"
    );
}

#[tokio::test]
async fn the_results_of_a_step_go_to_the_model_as_one_message_in_call_order() {
    let rule = |r: &Request| match results_in(r) {
        0 => Reply::calls(&[
            ("a", "look", json!({"n": 1})),
            ("b", "look", json!({"n": 2})),
            ("c", "look", json!({"n": 3})),
        ]),
        _ => Reply::text("好"),
    };
    let l = lp("machine-results", vec![Probe::ok("look")], None, rule).await;
    l.say("c1", "看").await;
    l.wait("turn.ended", 1).await;
    let last = l.gw.steps()[1].messages.last().cloned().unwrap();
    let ids: Vec<String> = last
        .content
        .iter()
        .filter_map(|p| match p {
            Part::ToolResult { id, .. } => Some(id.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(ids, ["a", "b", "c"]);
}

// FR-loop-7
#[tokio::test]
async fn an_answer_without_tool_calls_ends_the_turn_as_done_after_one_step() {
    let s = setup("machine-done", 1).await;
    say_and_wait(&s, "hi").await;
    assert_eq!(ended(&s).await["reason"], "done");
    assert_eq!(s.fake.calls().len(), 1);
}

// FR-prov-22
#[tokio::test]
async fn a_model_that_fails_ends_the_turn_with_its_kind_and_message() {
    let s = setup("machine-failed", 1).await;
    s.fake.script(
        1,
        vec![crate::test_support::Step::Fail(ErrorKind::AuthInvalid)],
    );
    say_and_wait(&s, "hi").await;
    let body = ended(&s).await;
    assert_eq!(body["reason"], "failed");
    assert_eq!(body["error_kind"], "auth_invalid");
    assert_eq!(body["message"], ErrorKind::AuthInvalid.label());
}

#[tokio::test]
async fn a_conversation_that_cannot_fit_ends_with_the_too_long_message() {
    let l = lp("machine-toolong", Vec::new(), None, |_: &Request| {
        Reply::fail(ErrorKind::ContextTooLong)
    })
    .await;
    l.say("c1", "很長的對話").await;
    l.wait("turn.ended", 1).await;
    let body = l.ended().await;
    assert_eq!(body["reason"], "failed");
    assert_eq!(body["error_kind"], "context_too_long");
    assert_eq!(
        anybot_core::flat(body["message"].as_str().unwrap()),
        super::machine::TOO_LONG
    );
}

// FR-loop-8
#[tokio::test]
async fn reaching_the_step_limit_pauses_before_the_next_step_and_stopping_ends_the_turn() {
    let rule = |r: &Request| Reply::calls(&[("c", "look", json!({"n": results_in(r)}))]);
    let l = lp("machine-limit", vec![Probe::ok("look")], None, rule).await;
    l.set("bot.max_steps", json!(1)).await;
    l.say("c1", "做").await;
    l.wait("loop.paused", 1).await;
    assert_eq!(
        l.gw.steps().len(),
        1,
        "no second step before the user decides"
    );
    assert_eq!(prompts_of(&l).await.len(), 1);
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(
        l.bodies("turn.ended").await.is_empty(),
        "the turn waits at the card"
    );
    assert!(l.agent.decide(l.thread, Decision::Stop));
    l.wait("turn.ended", 1).await;
    assert_eq!(l.ended().await["reason"], "stopped");
}

#[tokio::test]
async fn stopping_a_turn_that_is_answering_ends_it_as_stopped() {
    let s = setup("machine-stop", 1).await;
    s.fake.script(
        1,
        vec![
            crate::test_support::Step::Text("寫到一半"),
            crate::test_support::Step::Hang,
        ],
    );
    s.agent
        .send(s.thread, "c1".into(), "hi".into(), crate::SendMode::Queue)
        .await
        .unwrap();
    crate::test_support::wait_delta(&s).await;
    assert!(s.agent.stop(s.thread));
    wait_for(&s.db, s.thread, "turn.ended", 1).await;
    assert_eq!(ended(&s).await["reason"], "stopped");
}

// FR-loop-3: the first step of a turn is logged as what was added to the last prompt of the
// conversation, and every step's prompt still reads back as what the model was sent.
#[tokio::test]
async fn a_turns_first_prompt_builds_on_the_last_one_of_the_conversation() {
    let rule = |r: &Request| match results_in(r) {
        0 => Reply::calls(&[("c1", "look", json!({}))]),
        _ => Reply::text("好"),
    };
    let l = lp("machine-prompt-turns", vec![Probe::ok("look")], None, rule).await;
    l.say("c1", "看").await;
    l.wait("turn.ended", 1).await;
    l.say("c2", "再看").await;
    l.wait("turn.ended", 2).await;
    let events =
        l.db.thread_events_of_kind(l.thread, "step.prompt", 0, u64::MAX)
            .await
            .unwrap();
    assert_eq!(events.len(), 3);
    let body = |i: usize| -> Value { serde_json::from_str(&events[i].data.body).unwrap() };
    assert!(body(2)["after"]["turn"].is_i64(), "{}", body(2));
    let whole = body(0)["messages"].as_array().unwrap().len();
    assert!(body(2)["messages"].as_array().unwrap().len() < whole + 4);
    assert!(body(2)["after"]["len"].as_u64().unwrap() > 0);
    let sent = l.gw.steps();
    assert_eq!(sent.len(), 3);
    for (i, e) in events.iter().enumerate() {
        let (turn, step) = (e.data.turn_id.unwrap(), e.data.step.unwrap());
        let got = l
            .agent
            .step_prompt(l.thread, turn, u32::try_from(step).unwrap())
            .await
            .unwrap();
        let expected = crate::looping::prompt_json(&sent[i].messages);
        assert_eq!(Value::Array(got), expected, "step {i}");
    }
}
