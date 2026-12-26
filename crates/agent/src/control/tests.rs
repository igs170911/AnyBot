//! Tests of what the user does about a paused turn and a long conversation:
//! resume, the length bar, 「整理對話」 and reading a step's prompt back.

use std::sync::Arc;

use anybot_provider::{ErrorKind, Request};
use anybot_store::{BotModel, NewBot, NewProvider};
use serde_json::json;

use crate::test_support::lp::{L, lp};
use crate::test_support::scripted::{Reply, is_aside, is_summary};
use crate::test_support::{Fake, ev, temp_db};
use crate::{Agent, Error, Gateway};

fn plain(r: &Request) -> Reply {
    if is_aside(r) {
        Reply::summary("目標：整理")
    } else {
        Reply::text("好的")
    }
}

/// `n` finished turns, each with a long question.
async fn talked(name: &str, n: usize, rule: fn(&Request) -> Reply) -> L {
    let l = lp(name, vec![], None, rule).await;
    l.tune(|t| t.keep = 2);
    for i in 0..n {
        l.say(&format!("c{i}"), &"字".repeat(200)).await;
        l.wait("turn.ended", i + 1).await;
        // a turn lets go of the thread a moment after storing its end
        while l.agent.is_running(l.thread) {
            tokio::task::yield_now().await;
        }
    }
    l
}

fn code(e: &Error) -> String {
    e.to_string()
}

#[tokio::test]
async fn resume_and_summarize_wait_while_a_turn_runs() {
    let l = lp("ctl-busy", vec![], None, |_| Reply {
        events: vec![anybot_provider::Event::TextDelta {
            text: "寫到一半".into(),
        }],
        hang: true,
        ..Reply::default()
    })
    .await;
    l.say("c1", "嗨").await;
    l.wait("turn.started", 1).await;
    assert!(l.agent.is_running(l.thread));
    let r = l.agent.resume(l.thread).await;
    assert!(matches!(r, Err(Error::Busy)), "{r:?}");
    assert!(matches!(
        l.agent.summarize_now(l.thread).await,
        Err(Error::Busy)
    ));
    assert!(l.agent.stop(l.thread));
    l.wait("turn.ended", 1).await;
}

#[tokio::test]
async fn resume_on_an_empty_thread_is_refused() {
    let l = lp("ctl-empty", vec![], None, plain).await;
    let err = l.agent.resume(l.thread).await.unwrap_err();
    assert!(code(&err).contains("turn_not_interrupted"), "{err}");
}

#[tokio::test]
async fn resume_closes_an_open_turn_and_goes_on() {
    let l = lp("ctl-resume", vec![], None, plain).await;
    // a turn the server never finished: started, with no end
    let mut started = ev(l.thread, Some(1), "turn.started", &json!({}));
    started.bot_id = Some(l.bot);
    let said = ev(l.thread, None, "chat.user", &json!({ "text": "嗨" }));
    l.db.append(said).await.unwrap();
    l.db.append(started).await.unwrap();
    l.db.append(ev(l.thread, Some(1), "step.model", &json!({})))
        .await
        .unwrap();
    l.agent.resume(l.thread).await.unwrap();
    l.wait("turn.ended", 2).await;
    let ends = l.bodies("turn.ended").await;
    assert_eq!(ends[0]["error_kind"], "interrupted");
    assert_eq!(ends[1]["reason"], "done");
}

#[tokio::test]
async fn summarize_needs_more_than_the_kept_messages() {
    let l = talked("ctl-few", 1, plain).await;
    // two messages and keep 2: nothing before them
    let err = l.agent.summarize_now(l.thread).await.unwrap_err();
    assert!(code(&err).contains("nothing_to_summarize"), "{err}");
}

#[tokio::test]
async fn summarize_without_a_model_is_refused() {
    let l = talked("ctl-nomodel", 3, plain).await;
    l.db.set_bot_models(l.bot, Vec::new()).await.unwrap();
    let err = l.agent.summarize_now(l.thread).await.unwrap_err();
    assert!(code(&err).contains("no_model"), "{err}");
}

#[tokio::test]
async fn an_empty_summary_is_not_stored() {
    let l = talked("ctl-blank", 3, |r| {
        if is_aside(r) {
            Reply::text("  \n ")
        } else {
            Reply::text("好的")
        }
    })
    .await;
    let err = l.agent.summarize_now(l.thread).await.unwrap_err();
    assert!(code(&err).contains("summary_empty"), "{err}");
    assert!(l.bodies("context.summary").await.is_empty());
}

#[tokio::test]
async fn a_failed_summary_says_why_and_stores_nothing() {
    let l = talked("ctl-fail", 3, |r| {
        if is_aside(r) {
            Reply::fail(ErrorKind::AuthInvalid)
        } else {
            Reply::text("好的")
        }
    })
    .await;
    let err = l.agent.summarize_now(l.thread).await.unwrap_err();
    assert!(code(&err).contains("summarize_failed"), "{err}");
    assert!(l.bodies("context.summary").await.is_empty());
}

#[tokio::test]
async fn the_summary_is_written_by_the_bots_own_model() {
    let l = talked("ctl-model", 3, plain).await;
    l.agent.summarize_now(l.thread).await.unwrap();
    let asked = |l: &L| -> Vec<String> {
        l.gw.requests()
            .iter()
            .filter(|r| is_summary(r))
            .map(|r| r.model.clone())
            .collect()
    };
    assert_eq!(asked(&l), ["m0"]);
}

#[tokio::test]
async fn a_manual_summary_records_where_it_stops_and_what_the_user_said() {
    let l = talked("ctl-body", 3, plain).await;
    l.agent.summarize_now(l.thread).await.unwrap();
    let bodies = l.bodies("context.summary").await;
    assert_eq!(bodies.len(), 1);
    let b = &bodies[0];
    assert_eq!(b["manual"], true);
    assert!(b["text"].as_str().unwrap().starts_with("目標：整理"));
    assert!(b["keep_from_seq"].as_u64().unwrap() > 0);
    assert_eq!(b["usage"]["input"], 10);
    assert_eq!(b["usage"]["output"], 5);
    // everything before the boundary is covered: the first two questions
    assert_eq!(b["recent_user"].as_array().unwrap().len(), 2);
    // asking again at once has nothing new to cover
    let err = l.agent.summarize_now(l.thread).await.unwrap_err();
    assert!(code(&err).contains("nothing_to_summarize"), "{err}");
}

// INV-ctx-10: pressing it on a full conversation always makes room, however few messages it has.
#[tokio::test]
async fn a_full_conversation_of_few_messages_can_be_summarised() {
    let l = talked("ctl-few-long", 2, plain).await;
    l.tune(|t| t.keep = 6);
    let err = l.agent.summarize_now(l.thread).await.unwrap_err();
    assert!(code(&err).contains("nothing_to_summarize"), "{err}");
    let long = l.agent.context_info(l.thread).await.unwrap().tokens;
    l.tune(|t| t.window = long);
    l.agent.summarize_now(l.thread).await.unwrap();
    assert_eq!(l.bodies("context.summary").await.len(), 1);
}

// INV-ctx-10
#[tokio::test]
async fn long_results_that_stay_after_a_summary_are_put_away_when_it_is_still_full() {
    let l = talked("ctl-results", 3, plain).await;
    let turn = l.bodies("turn.started").await.len() as i64;
    let body = json!({ "id": "t1", "name": "look", "text": "x".repeat(8_000) });
    let done = ev(l.thread, Some(turn), "tool.finished", &body);
    l.db.append(done).await.unwrap();
    l.tune(|t| t.window = 3_000);
    l.agent.summarize_now(l.thread).await.unwrap();
    assert_eq!(l.bodies("context.collapsed").await.len(), 1);
}

// FR-loop-13, FR-loop-20
#[tokio::test]
async fn the_length_bar_follows_the_internal_values() {
    let l = talked("ctl-bar", 2, plain).await;
    l.tune(|t| {
        t.window = 4000;
        t.start_pct = 20;
        t.stop_pct = 40;
    });
    let i = l.agent.context_info(l.thread).await.unwrap();
    assert_eq!((i.window, i.start_pct, i.stop_pct), (4000, 20, 40));
    assert_eq!(u64::from(i.percent), i.tokens * 100 / 4000);
    assert!(!i.summarized);
}

// INV-ctx-11
#[tokio::test]
async fn the_length_an_external_agent_says_is_the_one_shown() {
    let l = talked("ctl-own", 1, plain).await;
    let info = || async { l.agent.context_info(l.thread).await.unwrap() };
    let own = l.db.get_bot_models(l.bot).await.unwrap().remove(0);
    let call = |model: &str, used: Option<u64>| {
        let mut body = json!({ "provider_id": own.provider_id, "model": model, "input": 0 });
        if let Some(used) = used {
            body["context_used"] = json!(used);
            body["context_window"] = json!(1_000_000);
        }
        ev(l.thread, Some(1), "model.call", &body)
    };
    assert!(!info().await.own);
    l.db.append(call(&own.model, Some(284_000))).await.unwrap();
    // one that failed before it said anything, and another model, change nothing
    l.db.append(call(&own.model, None)).await.unwrap();
    l.db.append(call("another", Some(9))).await.unwrap();
    let i = info().await;
    assert_eq!((i.tokens, i.window, i.percent), (284_000, 1_000_000, 28));
    assert!(i.own);
}

#[tokio::test]
async fn the_latest_real_count_corrects_the_guess() {
    let l = talked("ctl-learn", 1, plain).await;
    let tokens = || async { l.agent.context_info(l.thread).await.unwrap().tokens };
    let own = l.db.get_bot_models(l.bot).await.unwrap().remove(0);
    let call = |input: u64, est: u64| {
        let body = json!({ "provider_id": own.provider_id, "model": own.model, "input": input, "est_input": est });
        ev(l.thread, Some(1), "model.call", &body)
    };
    // the service read exactly what was guessed: the raw guess
    l.db.append(call(1000, 1000)).await.unwrap();
    let raw = tokens().await;
    // the service counted double
    l.db.append(call(2000, 1000)).await.unwrap();
    assert!(tokens().await.abs_diff(raw * 2) <= 2);
    // a count with nothing to compare is skipped, so the one before stands
    l.db.append(call(0, 500)).await.unwrap();
    assert!(tokens().await.abs_diff(raw * 2) <= 2);
    // the newest one wins
    l.db.append(call(500, 1000)).await.unwrap();
    assert!(tokens().await.abs_diff(raw / 2) <= 2);
}

#[tokio::test]
async fn a_group_chat_is_measured_for_its_first_member() {
    let db = temp_db("ctl-group");
    let fake = Arc::new(Fake::default());
    let gw: Arc<dyn Gateway> = fake;
    let agent = Agent::new(db.clone(), gw);
    let mut members = Vec::new();
    for n in ["甲", "乙"] {
        let p = db
            .add_provider(NewProvider::api(n, "openai", "http://127.0.0.1:1"))
            .await
            .unwrap();
        let bot = db
            .create_bot(NewBot {
                name: n.into(),
                description: String::new(),
                instructions: String::new(),
                face: anybot_core::face_from_name(n),
                pinned: true,
                sort: None,
                group_id: None,
            })
            .await
            .unwrap();
        let m = BotModel {
            rank: 0,
            provider_id: p.id,
            model: "m".into(),
            thinking: "auto".into(),
        };
        db.set_bot_models(bot.id, vec![m]).await.unwrap();
        members.push(bot.id);
    }
    let group = db.create_group_chat(None, None).await.unwrap();
    let thread = db.thread_for_bot(group.id).await.unwrap().unwrap().id;
    let info = agent.context_info(thread).await.unwrap();
    assert_eq!(info.window, 128_000);
    assert!(info.tokens > 0);
    assert!(!info.summarized);
}

// FR-loop-3
#[tokio::test]
async fn a_step_prompt_is_put_back_together_per_turn() {
    let l = lp("ctl-prompt", vec![], None, plain).await;
    let prompt = |turn: i64, step: i64, body: serde_json::Value| {
        let mut e = ev(l.thread, Some(turn), "step.prompt", &body);
        e.step = Some(step);
        e
    };
    let m = |t: &str| json!({ "role": "user", "text": t });
    for e in [
        prompt(1, 1, json!({ "messages": [m("a"), m("b")] })),
        prompt(1, 2, json!({ "after": { "len": 2 }, "messages": [m("c")] })),
        // a prompt that did not grow from the last one starts over
        prompt(1, 3, json!({ "messages": [m("x")] })),
        prompt(2, 1, json!({ "messages": [m("other")] })),
    ] {
        l.db.append(e).await.unwrap();
    }
    let got = |step: u32| l.agent.step_prompt(l.thread, 1, step);
    assert_eq!(got(1).await.unwrap(), [m("a"), m("b")]);
    assert_eq!(got(2).await.unwrap(), [m("a"), m("b"), m("c")]);
    assert_eq!(got(3).await.unwrap(), [m("x")]);
    // a shorter `after` cuts the earlier prompt back first
    l.db.append({
        let mut e = ev(
            l.thread,
            Some(1),
            "step.prompt",
            &json!({ "after": { "len": 1 }, "messages": [m("y")] }),
        );
        e.step = Some(4);
        e
    })
    .await
    .unwrap();
    assert_eq!(got(4).await.unwrap(), [m("x"), m("y")]);
    // a turn or thread with no prompts is not found
    assert!(matches!(
        l.agent.step_prompt(l.thread, 9, 1).await,
        Err(Error::NotFound)
    ));
}
