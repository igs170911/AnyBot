//! Tests of one turn: streaming, stopping, falling back.

use std::time::Duration;

use anybot_provider::ErrorKind;
use anybot_store::{BotModel, Event};
use serde_json::Value;

use crate::SendMode;
use crate::projection::{Item, Status};
use crate::test_support::{Setup, Step, kinds, setup, wait_for, wait_idle};

async fn say(s: &Setup, id: &str, text: &str) {
    s.agent
        .send(s.thread, id.into(), text.into(), SendMode::Queue)
        .await
        .unwrap();
}

async fn bot_item(s: &Setup) -> Item {
    let page = s.agent.messages(s.thread, None, 50).await.unwrap();
    page.items
        .into_iter()
        .rfind(|i| matches!(i, Item::Bot { .. }))
        .unwrap()
}

fn body(e: &Event) -> Value {
    serde_json::from_str(&e.data.body).unwrap()
}

#[tokio::test]
async fn turn_streams_deltas_then_done() {
    let s = setup("turn-done", 1).await;
    s.fake.script(
        1,
        vec![
            Step::Text("你"),
            Step::Text("好"),
            Step::Usage(7, 3),
            Step::Done,
        ],
    );
    say(&s, "c1", "嗨").await;
    wait_for(&s.db, s.thread, "turn.ended", 1).await;
    wait_idle(&s).await;
    let mut k = kinds(&s.db, s.thread).await;
    k.retain(|k| k != "memory.carried");
    assert_eq!(k[0], "chat.user");
    assert_eq!(k[1], "turn.started");
    assert_eq!(&k[k.len() - 3..], ["model.call", "text.done", "turn.ended"]);
    let page = s.agent.messages(s.thread, None, 50).await.unwrap();
    assert!(!page.running);
    match &page.items[1] {
        Item::Bot {
            text,
            status,
            input,
            output,
            model,
            ..
        } => {
            assert_eq!(text, "你好");
            assert_eq!(*status, Status::Done);
            assert_eq!((*input, *output), (Some(7), Some(3)));
            assert_eq!(model.as_deref(), Some("m0"));
        }
        other => unreachable!("{other:?}"),
    }
    // the prompt carried the Bot's instructions and the question
    let calls = s.fake.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].1.messages.len(), 2);
}

// FR-loop-16
#[tokio::test]
async fn stop_keeps_partial_text() {
    let s = setup("turn-stop", 1).await;
    s.fake.script(1, vec![Step::Text("寫到一半"), Step::Hang]);
    say(&s, "c1", "嗨").await;
    // wait until the delta is stored
    for _ in 0..200 {
        let page = s.agent.messages(s.thread, None, 50).await.unwrap();
        if matches!(page.items.get(1), Some(Item::Bot { text, .. }) if text == "寫到一半") {
            assert!(page.running);
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert!(s.agent.stop(s.thread));
    wait_for(&s.db, s.thread, "turn.ended", 1).await;
    let events = s.db.thread_history(s.thread).await.unwrap();
    let done = events.iter().find(|e| e.data.kind == "text.done").unwrap();
    assert_eq!(body(done)["text"], "寫到一半");
    assert_eq!(body(done)["interrupted"], true);
    match bot_item(&s).await {
        Item::Bot {
            status: Status::Stopped,
            text,
            interrupted: true,
            ..
        } => assert_eq!(text, "寫到一半"),
        other => unreachable!("{other:?}"),
    }
    assert!(!s.agent.is_running(s.thread));
}

async fn two_models(s: &Setup) {
    let main = s.db.get_bot_models(s.bot).await.unwrap();
    let mut all: Vec<BotModel> = main;
    all.push(BotModel {
        rank: 1,
        provider_id: 2,
        model: "m1".into(),
        thinking: "auto".into(),
    });
    s.db.set_bot_models(s.bot, all).await.unwrap();
}

// FR-prov-23
#[tokio::test]
async fn a_failed_call_is_logged_with_what_the_service_said() {
    let s = setup("turn-errmsg", 1).await;
    s.fake.script(1, vec![Step::Fail(ErrorKind::QuotaExceeded)]);
    say(&s, "c1", "嗨").await;
    wait_for(&s.db, s.thread, "turn.ended", 1).await;
    let events = s.db.thread_history(s.thread).await.unwrap();
    let call = events.iter().find(|e| e.data.kind == "model.call").unwrap();
    assert_eq!(body(call)["error_kind"], "quota_exceeded");
    assert_eq!(
        anybot_core::flat(body(call)["error_message"].as_str().unwrap()),
        "kind_quota_exceeded"
    );
}

// FR-prov-21
#[tokio::test]
async fn fallback_on_auth_error_writes_note() {
    let s = setup("turn-fallback", 2).await;
    two_models(&s).await;
    s.fake.script(1, vec![Step::Fail(ErrorKind::AuthInvalid)]);
    s.fake.script(2, vec![Step::Text("備用回答"), Step::Done]);
    say(&s, "c1", "嗨").await;
    wait_for(&s.db, s.thread, "turn.ended", 1).await;
    let events = s.db.thread_history(s.thread).await.unwrap();
    let sw = events
        .iter()
        .find(|e| e.data.kind == "model.switched")
        .unwrap();
    assert!(
        body(sw)["reason"]
            .as_str()
            .unwrap()
            .contains("reason_auth_invalid")
    );
    assert_eq!(body(sw)["to"]["model"], "m1");
    match bot_item(&s).await {
        Item::Bot {
            text,
            status: Status::Done,
            model,
            notes,
            ..
        } => {
            assert_eq!(text, "備用回答");
            assert_eq!(model.as_deref(), Some("m1"));
            assert_eq!(notes.len(), 1);
        }
        other => unreachable!("{other:?}"),
    }
    // the failed model rests: the next turn goes straight to the second one
    say(&s, "c2", "再來").await;
    wait_for(&s.db, s.thread, "turn.ended", 2).await;
    let providers: Vec<i64> = s.fake.calls().iter().map(|c| c.0).collect();
    assert_eq!(providers, [1, 2, 2]);
}

// INV-provider-2
#[tokio::test]
async fn no_fallback_after_only_an_arguments_piece() {
    let s = setup("turn-nofallback-args", 2).await;
    two_models(&s).await;
    s.fake.script(
        1,
        vec![
            Step::ArgsPiece("{\"a\":"),
            Step::Fail(ErrorKind::Unreachable),
        ],
    );
    say(&s, "c1", "嗨").await;
    wait_for(&s.db, s.thread, "turn.ended", 1).await;
    assert!(
        !kinds(&s.db, s.thread)
            .await
            .contains(&"model.switched".to_owned())
    );
    assert_eq!(s.fake.calls().len(), 1);
}

#[tokio::test]
async fn no_fallback_after_output_started() {
    let s = setup("turn-nofallback", 2).await;
    two_models(&s).await;
    s.fake.script(
        1,
        vec![Step::Text("說了一半"), Step::Fail(ErrorKind::Unreachable)],
    );
    say(&s, "c1", "嗨").await;
    wait_for(&s.db, s.thread, "turn.ended", 1).await;
    assert!(
        !kinds(&s.db, s.thread)
            .await
            .contains(&"model.switched".to_owned())
    );
    assert_eq!(s.fake.calls().len(), 1);
    match bot_item(&s).await {
        Item::Bot {
            status: Status::Failed,
            text,
            error: Some(e),
            interrupted: true,
            ..
        } => {
            assert_eq!(text, "說了一半");
            assert_eq!(e.kind.as_deref(), Some("unreachable"));
        }
        other => unreachable!("{other:?}"),
    }
}

#[tokio::test]
async fn all_models_failing_ends_failed_with_last_error() {
    let s = setup("turn-allfail", 2).await;
    two_models(&s).await;
    s.fake.script(1, vec![Step::Fail(ErrorKind::AuthInvalid)]);
    s.fake.script(2, vec![Step::Fail(ErrorKind::QuotaExceeded)]);
    say(&s, "c1", "嗨").await;
    wait_for(&s.db, s.thread, "turn.ended", 1).await;
    match bot_item(&s).await {
        Item::Bot {
            status: Status::Failed,
            error: Some(e),
            ..
        } => assert_eq!(e.kind.as_deref(), Some("quota_exceeded")),
        other => unreachable!("{other:?}"),
    }
}

#[tokio::test]
async fn turn_names_its_conversation_for_external_agents() {
    let s = setup("turn-session", 1).await;
    say(&s, "c1", "嗨").await;
    wait_for(&s.db, s.thread, "turn.ended", 1).await;
    let calls = s.fake.calls();
    assert_eq!(calls[0].1.session, Some(s.thread.to_string()));
}

#[tokio::test]
async fn acting_without_asking_writes_a_notice_and_ends_the_turn() {
    let s = setup("turn-notice", 1).await;
    s.fake.script(
        1,
        vec![
            Step::Text("先看看"),
            Step::Notice("Claude Code 沒先問就動手，已經停下來"),
            Step::Done,
        ],
    );
    say(&s, "c1", "嗨").await;
    wait_for(&s.db, s.thread, "turn.ended", 1).await;
    wait_idle(&s).await;
    let page = s.agent.messages(s.thread, None, 50).await.unwrap();
    let notice = page.items.iter().find_map(|i| match i {
        Item::Notice { text, .. } => Some(text.clone()),
        _ => None,
    });
    assert_eq!(
        notice.as_deref(),
        Some("Claude Code 沒先問就動手，已經停下來")
    );
    assert!(!page.running);
    let events = s.db.thread_history(s.thread).await.unwrap();
    let call = events.iter().find(|e| e.data.kind == "model.call").unwrap();
    assert_eq!(body(call)["error_kind"], "other");
}

#[tokio::test]
async fn a_note_stays_with_the_answer() {
    let s = setup("turn-note", 1).await;
    s.fake.script(
        1,
        vec![
            Step::Note("換不了模型，用預設"),
            Step::Text("好"),
            Step::Done,
        ],
    );
    say(&s, "c1", "嗨").await;
    wait_for(&s.db, s.thread, "turn.ended", 1).await;
    match bot_item(&s).await {
        Item::Bot { notes, text, .. } => {
            assert_eq!(notes, ["換不了模型，用預設"]);
            assert_eq!(text, "好");
        }
        other => unreachable!("{other:?}"),
    }
}

#[tokio::test]
async fn plan_usage_is_stored_and_not_written_into_the_chat() {
    let s = setup("turn-plan", 1).await;
    s.fake.script(
        1,
        vec![
            Step::Plan("five_hour", 32.0),
            Step::Plan("seven_day", 18.0),
            Step::Text("好"),
            Step::Done,
        ],
    );
    say(&s, "c1", "嗨").await;
    wait_for(&s.db, s.thread, "turn.ended", 1).await;
    let plan = s.db.get_provider(1).await.unwrap().unwrap().plan.unwrap();
    assert_eq!(plan["five_hour"]["percent"], 32.0);
    assert_eq!(plan["seven_day"]["percent"], 18.0);
    assert!(
        !kinds(&s.db, s.thread)
            .await
            .iter()
            .any(|k| k == "provider.plan")
    );
}

// INV-ctx-11
#[tokio::test]
async fn what_an_agent_says_of_its_length_is_what_the_bar_shows() {
    let s = setup("turn-context", 1).await;
    let said = vec![
        Step::Context(50_000, 200_000),
        Step::Text("好"),
        // the latest word of the turn counts
        Step::Context(62_000, 200_000),
        Step::Done,
    ];
    s.fake.script(1, said);
    say(&s, "c1", "嗨").await;
    wait_for(&s.db, s.thread, "turn.ended", 1).await;
    let info = s.agent.context_info(s.thread).await.unwrap();
    assert_eq!((info.tokens, info.percent, info.own), (62_000, 31, true));
}

// FR-prov-9
#[tokio::test]
async fn a_changed_model_leaves_a_note_beside_the_next_answer() {
    let s = setup("turn-changed", 2).await;
    say(&s, "c1", "第一個").await;
    wait_for(&s.db, s.thread, "turn.ended", 1).await;
    let notes = |item: Item| match item {
        Item::Bot { notes, .. } => notes,
        other => unreachable!("{other:?}"),
    };
    assert!(
        notes(bot_item(&s).await).is_empty(),
        "the first answer has no note"
    );
    let other = BotModel {
        rank: 0,
        provider_id: 2,
        model: "m1".into(),
        thinking: "auto".into(),
    };
    s.db.set_bot_models(s.bot, vec![other]).await.unwrap();
    say(&s, "c2", "第二個").await;
    wait_for(&s.db, s.thread, "turn.ended", 2).await;
    let got = notes(bot_item(&s).await);
    assert_eq!(got.len(), 1, "{got:?}");
    assert!(
        got[0].contains("note_model_switched") && got[0].contains("m1・"),
        "{got:?}"
    );
    // the note is not part of what the model is sent
    let sent = format!("{:?}", s.fake.calls().last().unwrap().1.messages);
    assert!(!sent.contains("note_model_switched"), "{sent}");
    // a third answer with the same model has no new note
    say(&s, "c3", "第三個").await;
    wait_for(&s.db, s.thread, "turn.ended", 3).await;
    assert!(notes(bot_item(&s).await).is_empty());
}
