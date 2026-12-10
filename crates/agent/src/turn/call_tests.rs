//! Tests of one step's call to the model: the events written from its stream, the call log,
//! counting, and moving on to the next model.

use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};

use anybot_provider::{ErrorKind, Event, ProviderError, Request};
use anybot_store::BotModel;
use serde_json::{Value, json};
use tokio::sync::mpsc;

use crate::Gateway;
use crate::test_support::lp::lp;
use crate::test_support::scripted::{Probe, Reply, results_in};
use crate::test_support::{Setup, Step, build, open_toolbox, setup, wait_for, wait_idle};

async fn bodies(s: &Setup, kind: &str) -> Vec<Value> {
    s.db.thread_history(s.thread)
        .await
        .unwrap()
        .into_iter()
        .filter(|e| e.data.kind == kind)
        .map(|e| serde_json::from_str(&e.data.body).unwrap())
        .collect()
}

/// The `text.delta` bodies of the first turn (they are kept apart from the other events).
async fn deltas(db: &anybot_store::Db, thread: i64) -> Vec<Value> {
    db.turn_deltas(thread, 1, u64::MAX)
        .await
        .unwrap()
        .into_iter()
        .map(|e| serde_json::from_str(&e.data.body).unwrap())
        .collect()
}

async fn say_and_wait(s: &Setup, text: &str) {
    s.agent
        .send(s.thread, "c1".into(), text.into(), crate::SendMode::Queue)
        .await
        .unwrap();
    wait_for(&s.db, s.thread, "turn.ended", 1).await;
    wait_idle(s).await;
}

async fn two_models(s: &Setup) {
    let p2 =
        s.db.add_provider(anybot_store::NewProvider::api(
            "備用",
            "openai",
            "http://127.0.0.1:1",
        ))
        .await
        .unwrap();
    let mut models = s.db.get_bot_models(s.bot).await.unwrap();
    models.push(BotModel {
        rank: 1,
        provider_id: p2.id,
        model: "backup".into(),
        thinking: "auto".into(),
    });
    s.db.set_bot_models(s.bot, models).await.unwrap();
}

#[tokio::test]
async fn the_pieces_of_an_answer_are_written_as_text_events_that_add_up() {
    let s = setup("call-text", 1).await;
    s.fake.script(
        1,
        vec![
            Step::Text("一"),
            Step::Text("二"),
            Step::Text("三"),
            Step::Done,
        ],
    );
    say_and_wait(&s, "數").await;
    let deltas = deltas(&s.db, s.thread).await;
    let joined: String = deltas.iter().map(|d| d["text"].as_str().unwrap()).collect();
    assert_eq!(joined, "一二三");
    assert!(
        !deltas.is_empty() && deltas.len() <= 3,
        "neighbouring pieces may be joined"
    );
    assert_eq!(bodies(&s, "text.done").await[0]["text"], "一二三");
}

#[tokio::test]
async fn reasoning_is_kept_apart_from_the_answer() {
    let rule = |_: &Request| Reply {
        events: vec![
            Event::ThinkingDelta { text: "想".into() },
            Event::ThinkingSignature {
                signature: "sig".into(),
            },
            Event::TextDelta { text: "答".into() },
            Event::Done {
                reason: anybot_provider::DoneReason::Stop,
            },
        ],
        ..Reply::default()
    };
    let l = lp("call-think", Vec::new(), None, rule).await;
    l.say("c1", "問").await;
    l.wait("turn.ended", 1).await;
    let text: String = deltas(&l.db, l.thread)
        .await
        .iter()
        .map(|d| d["text"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(text, "答", "the reasoning is not part of the visible text");
}

#[tokio::test]
async fn a_later_step_starts_a_new_paragraph() {
    let rule = |r: &Request| match results_in(r) {
        0 => Reply::calls(&[("c1", "act", json!({}))]).with_text("先做這個。"),
        _ => Reply::text("做完了。"),
    };
    let l = lp("call-gap", vec![Probe::ok("act")], None, rule).await;
    l.say("c1", "做").await;
    l.wait("turn.ended", 1).await;
    let text: String = deltas(&l.db, l.thread)
        .await
        .iter()
        .map(|d| d["text"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(text, "先做這個。\n\n做完了。");
}

// FR-prov-23
#[tokio::test]
async fn every_call_is_logged_with_its_model_and_counts() {
    let s = setup("call-log", 1).await;
    s.fake
        .script(1, vec![Step::Text("好"), Step::Usage(30, 12), Step::Done]);
    say_and_wait(&s, "hi").await;
    let calls = bodies(&s, "model.call").await;
    assert_eq!(calls.len(), 1);
    let c = &calls[0];
    assert_eq!(
        (
            c["model"].as_str(),
            c["input"].as_u64(),
            c["output"].as_u64()
        ),
        (Some("m0"), Some(30), Some(12))
    );
    assert!(c["est_input"].as_u64().unwrap() > 0);
    assert!(c["duration_ms"].is_u64());
    assert_eq!(c["error_kind"], Value::Null);
    assert_eq!(
        c["provider_id"],
        s.db.get_bot_models(s.bot).await.unwrap()[0].provider_id
    );
}

#[tokio::test]
async fn the_counts_of_all_steps_are_added_up_for_the_turn() {
    let rule = |r: &Request| match results_in(r) {
        0 => Reply::calls(&[("c1", "act", json!({}))]),
        _ => Reply::text("好"),
    };
    let l = lp("call-total", vec![Probe::ok("act")], None, rule).await;
    l.say("c1", "做").await;
    l.wait("turn.ended", 1).await;
    let usage = &l.ended().await["usage"];
    assert_eq!(
        usage["input"], 10,
        "the calling step reports none, the answering step 10"
    );
    assert_eq!(usage["output"], 5);
    assert_eq!(l.bodies("model.call").await.len(), 2);
}

#[tokio::test]
async fn the_model_is_shown_the_tools_with_their_descriptions_and_schemas() {
    let l = lp(
        "call-tools",
        vec![Probe::ok("alpha"), Probe::ok("beta")],
        None,
        |_: &Request| Reply::text("好"),
    )
    .await;
    l.say("c1", "hi").await;
    l.wait("turn.ended", 1).await;
    let req = &l.gw.steps()[0];
    let names: Vec<&str> = req.tools.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["alpha", "beta"]);
    assert_eq!(req.tools[0].description, "測試工具");
    assert_eq!(req.tools[0].parameters, json!({"type": "object"}));
    assert!(req.host.is_some() && req.session.is_some());
}

// FR-prov-21
#[tokio::test]
async fn a_failing_model_gives_way_to_the_next_with_a_logged_switch_and_both_calls_logged() {
    let s = setup("call-switch", 1).await;
    two_models(&s).await;
    s.fake.script(1, vec![Step::Fail(ErrorKind::Temporary)]);
    let backup = s.db.get_bot_models(s.bot).await.unwrap()[1].provider_id;
    s.fake
        .script(backup, vec![Step::Text("備用答"), Step::Done]);
    say_and_wait(&s, "hi").await;
    let sw = bodies(&s, "model.switched").await;
    assert_eq!(sw.len(), 1);
    assert_eq!(sw[0]["from"]["model"], "m0");
    assert_eq!(sw[0]["to"]["model"], "backup");
    assert!(sw[0]["from"]["label"].is_string() && sw[0]["to"]["label"].is_string());
    assert!(anybot_core::flat(sw[0]["reason"].as_str().unwrap()).starts_with("reason_temporary"));
    let calls = bodies(&s, "model.call").await;
    assert_eq!(
        calls
            .iter()
            .map(|c| c["error_kind"].clone())
            .collect::<Vec<_>>(),
        [json!("temporary"), Value::Null]
    );
    assert!(calls[0]["error_message"].is_string());
    assert_eq!(bodies(&s, "text.done").await[0]["text"], "備用答");
}

// FR-prov-22
#[tokio::test]
async fn an_error_that_is_not_about_the_service_does_not_switch_models() {
    let s = setup("call-noswitch", 1).await;
    two_models(&s).await;
    s.fake.script(1, vec![Step::Fail(ErrorKind::Other)]);
    say_and_wait(&s, "hi").await;
    assert!(bodies(&s, "model.switched").await.is_empty());
    assert_eq!(bodies(&s, "turn.ended").await[0]["reason"], "failed");
}

/// A service that cannot even be started, then one that answers.
struct DownThenUp {
    seen: Mutex<Vec<i64>>,
}

impl Gateway for DownThenUp {
    fn chat(
        &self,
        provider_id: i64,
        _req: Request,
    ) -> Pin<Box<dyn Future<Output = Result<mpsc::Receiver<Event>, ProviderError>> + Send + '_>>
    {
        let first = {
            let mut seen = self.seen.lock().unwrap();
            seen.push(provider_id);
            seen.len() == 1
        };
        Box::pin(async move {
            if first {
                return Err(ProviderError::new(ErrorKind::Unreachable));
            }
            let (tx, rx) = mpsc::channel(4);
            tokio::spawn(async move {
                let _ = tx.send(Event::TextDelta { text: "好".into() }).await;
                let _ = tx
                    .send(Event::Done {
                        reason: anybot_provider::DoneReason::Stop,
                    })
                    .await;
            });
            Ok(rx)
        })
    }
}

#[tokio::test]
async fn a_service_that_cannot_be_started_fails_over_with_its_reason() {
    let gw = Arc::new(DownThenUp {
        seen: Mutex::default(),
    });
    let (db, agent, bot, thread) = build("call-down", 2, gw.clone(), open_toolbox()).await;
    agent
        .send(thread, "c1".into(), "hi".into(), crate::SendMode::Queue)
        .await
        .unwrap();
    wait_for(&db, thread, "turn.ended", 1).await;
    // (a thread title may be asked for after the answer, so only the first two calls count)
    let seen = gw.seen.lock().unwrap().clone();
    assert!(seen.len() >= 2 && seen[0] != seen[1], "{seen:?}");
    let events = db.thread_history(thread).await.unwrap();
    let sw = events
        .iter()
        .find(|e| e.data.kind == "model.switched")
        .unwrap();
    let body: Value = serde_json::from_str(&sw.data.body).unwrap();
    assert!(anybot_core::flat(body["reason"].as_str().unwrap()).starts_with("reason_unreachable"));
    assert_eq!(db.get_bot_models(bot).await.unwrap().len(), 2);
}

// A model the service does not have (404 "does not exist") goes on with the next one
#[test]
fn a_model_the_service_does_not_have_switches_to_the_next() {
    let r = crate::turn::switch_reason(ErrorKind::Unsupported).unwrap();
    assert!(anybot_core::flat(&r).starts_with("reason_unsupported"));
    assert!(crate::turn::switch_reason(ErrorKind::Other).is_none());
}

// NFR-act-6
#[tokio::test]
async fn a_message_with_a_key_in_it_is_scrubbed_in_the_call_log() {
    let rule = |_: &Request| Reply {
        events: vec![Event::Error {
            kind: ErrorKind::Other,
            message: "bad key sk-abc123def456 used".into(),
        }],
        ..Reply::default()
    };
    let l = lp("call-scrub", Vec::new(), None, rule).await;
    l.say("c1", "hi").await;
    l.wait("turn.ended", 1).await;
    let log = &l.bodies("model.call").await[0];
    assert_eq!(log["error_message"], "bad key *** used");
    assert_eq!(log["error_kind"], "other");
}

#[tokio::test]
async fn a_notice_goes_into_the_chat_and_a_note_stays_with_the_answer() {
    let s = setup("call-lines", 1).await;
    s.fake.script(
        1,
        vec![
            Step::Note("小註記"),
            Step::Text("答"),
            Step::Notice("大通知"),
            Step::Done,
        ],
    );
    say_and_wait(&s, "hi").await;
    assert_eq!(bodies(&s, "turn.note").await[0]["text"], "小註記");
    let notices =
        s.db.read_since(0, 1000)
            .await
            .unwrap()
            .into_iter()
            .filter(|e| e.data.kind == "chat.notice")
            .count();
    assert_eq!(notices, 1);
    assert_eq!(
        bodies(&s, "model.call").await[0]["error_kind"],
        "other",
        "a notice marks the call as failed in the log"
    );
}
