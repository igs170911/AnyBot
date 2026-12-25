//! Tests of who gets a notification and what it says, without any timing: events are handled directly.

use std::collections::HashMap;
use std::sync::atomic::Ordering;

use anybot_core::Lang;
use anybot_store::NewEvent;
use serde_json::{Value, json};

use super::*;
use crate::test_push::{FakePush, sub_for};
use crate::test_support::{temp_db, vault_of};

fn notice(kind: PushKind, body: &str) -> Notice {
    Notice::chat(kind, 3, 8, "小研".into(), body.into())
}

async fn state_with_device(name: &str, endpoint: &str) -> AppState {
    let db = temp_db(name);
    let state = AppState::new(db.clone(), vault_of(&db));
    db.create_device("dev1".into(), "手機".into(), String::new(), "hash".into())
        .await
        .unwrap();
    db.put_push_sub(sub_for("dev1", endpoint)).await.unwrap();
    state
}

async fn event(state: &AppState, kind: &str, body: Value, ids: Option<(i64, i64, i64)>) -> Event {
    let mut e = NewEvent::new(kind, "bot", body.to_string());
    if let Some((b, t, u)) = ids {
        (e.bot_id, e.thread_id, e.turn_id) = (Some(b), Some(t), Some(u));
    }
    let seq = state.db().append(e).await.unwrap();
    let page = state.db().read_since(seq - 1, 1).await.unwrap();
    page.into_iter().next().unwrap()
}

#[test]
fn the_payload_names_kind_tag_and_the_page_to_open() {
    for (kind, word) in [
        (PushKind::Done, "done"),
        (PushKind::Ask, "ask"),
        (PushKind::Approve, "approve"),
    ] {
        let p: Value = serde_json::from_slice(&notice(kind, "x").payload(Lang::En)).unwrap();
        assert_eq!(p["kind"], word);
        assert_eq!(p["tag"], "bot-3");
        assert_eq!(p["url"], "#/chat/3/8");
        assert_eq!(
            (p["title"].as_str(), p["body"].as_str()),
            (Some("小研"), Some("x"))
        );
    }
}

#[test]
fn an_empty_body_becomes_the_standard_line_in_the_devices_language() {
    for lang in [Lang::ZhTw, Lang::En] {
        let p: Value = serde_json::from_slice(&notice(PushKind::Done, "").payload(lang)).unwrap();
        assert_eq!(p["body"], anybot_core::text(lang, "push.done_body"));
    }
    assert_ne!(
        anybot_core::text(Lang::ZhTw, "push.done_body"),
        anybot_core::text(Lang::En, "push.done_body")
    );
}

#[test]
fn the_first_line_skips_blank_lines_and_markdown_marks_and_is_cut_at_100_characters() {
    assert_eq!(first_line("\n  \n> **Done** now"), "Done** now");
    assert_eq!(first_line("```rust\ncode"), "rust");
    assert_eq!(first_line("* `x`"), "x");
    assert_eq!(first_line("   \n\n"), "");
    let long = "字".repeat(150);
    assert_eq!(first_line(&long).chars().count(), 100);
}

#[tokio::test]
async fn no_subscription_for_the_kind_means_nobody_is_told() {
    let db = temp_db("notify-none");
    let state = AppState::new(db.clone(), vault_of(&db));
    assert_eq!(notify(&state, &notice(PushKind::Done, "x")).await, 0);
}

#[tokio::test]
async fn a_gone_subscription_is_deleted_and_a_failing_one_is_kept() {
    let fake = FakePush::start().await;
    let endpoint = format!("{}/e", fake.base);
    let state = state_with_device("notify-outcomes", &endpoint).await;
    fake.status.store(500, Ordering::Relaxed);
    assert_eq!(notify(&state, &notice(PushKind::Done, "x")).await, 0);
    assert!(state.db().get_push_sub("dev1").await.unwrap().is_some());
    fake.status.store(410, Ordering::Relaxed);
    assert_eq!(notify(&state, &notice(PushKind::Done, "x")).await, 0);
    assert!(state.db().get_push_sub("dev1").await.unwrap().is_none());
    assert_eq!(fake.count(), 2);
}

#[tokio::test]
async fn a_device_looking_at_the_thread_is_skipped() {
    let fake = FakePush::start().await;
    let state = state_with_device("notify-watching", &format!("{}/w", fake.base)).await;
    state.presence().report("dev1", Some(8));
    assert_eq!(notify(&state, &notice(PushKind::Done, "x")).await, 0);
    assert_eq!(fake.count(), 0);
    state.presence().report("dev1", Some(9));
    assert_eq!(notify(&state, &notice(PushKind::Done, "x")).await, 1);
}

#[tokio::test]
async fn a_finished_turn_is_told_once_with_its_own_answer_and_a_stopped_one_not_at_all() {
    let fake = FakePush::start().await;
    let state = state_with_device("notify-turn", &format!("{}/t", fake.base)).await;
    let mut texts = HashMap::new();
    let ids = Some((1, 2, 5));
    let said = event(&state, "text.done", json!({"text": "## 好了\n細節"}), ids).await;
    handle(&state, &said, &mut texts).await;
    assert_eq!(texts[&(2, 5)], "## 好了\n細節");
    assert_eq!(fake.count(), 0, "the answer alone tells nobody");
    let stopped = event(&state, "turn.ended", json!({"reason": "stopped"}), ids).await;
    handle(&state, &stopped, &mut texts).await;
    assert!(texts.is_empty(), "the turn's text is dropped when it ends");
    assert_eq!(fake.count(), 0);
    let said = event(&state, "text.done", json!({"text": "ok"}), Some((1, 2, 6))).await;
    handle(&state, &said, &mut texts).await;
    let done = event(
        &state,
        "turn.ended",
        json!({"reason": "done"}),
        Some((1, 2, 6)),
    )
    .await;
    handle(&state, &done, &mut texts).await;
    assert_eq!(fake.count(), 1);
}

#[tokio::test]
async fn an_approval_card_is_told_to_devices_that_want_approvals() {
    let fake = FakePush::start().await;
    let state = state_with_device("notify-gate", &format!("{}/g", fake.base)).await;
    let mut texts = HashMap::new();
    let card = event(
        &state,
        "gate.asked",
        json!({"shown": "make test"}),
        Some((1, 2, 3)),
    )
    .await;
    handle(&state, &card, &mut texts).await;
    assert_eq!(fake.count(), 1);
    let mut sub = sub_for("dev1", &format!("{}/g", fake.base));
    sub.approve = false;
    state.db().put_push_sub(sub).await.unwrap();
    handle(&state, &card, &mut texts).await;
    assert_eq!(fake.count(), 1);
}

/// The words of the last notice.
async fn told(state: &AppState) -> Value {
    let e = state.db().last_event_of(&["push.notice"]).await.unwrap();
    serde_json::from_str(&e.unwrap().data.body).unwrap()
}

// INV-follow-2
#[tokio::test]
async fn a_turn_that_gave_up_and_a_stuck_card_are_told() {
    let fake = FakePush::start().await;
    let state = state_with_device("notify-gave-up", &format!("{}/g", fake.base)).await;
    let mut texts = HashMap::new();
    let ids = Some((1, 2, 3));
    // a failure that is tried again by itself says nothing yet
    let failed = json!({ "reason": "failed", "usage": {}, "message": "x" });
    let e = event(&state, "turn.ended", failed, ids).await;
    handle(&state, &e, &mut texts).await;
    assert_eq!(fake.count(), 0);
    let mut e = NewEvent::new(
        "follow.gave_up",
        "bot",
        r#"{"message":"金鑰不對"}"#.to_owned(),
    );
    (e.bot_id, e.thread_id) = (Some(1), Some(2));
    let seq = state.db().append(e).await.unwrap();
    let e = state.db().read_since(seq - 1, 1).await.unwrap().remove(0);
    handle(&state, &e, &mut texts).await;
    assert_eq!(fake.count(), 1);
    let body = told(&state).await["body"].as_str().unwrap().to_owned();
    let said = anybot_core::render_coded(Lang::ZhTw, &body);
    assert!(
        said.contains("金鑰不對") && !said.contains("push_"),
        "{said}"
    );
    let stuck = json!({ "kind": "stuck", "summary": "找不到檔案" });
    let e = event(&state, "loop.paused", stuck, ids).await;
    handle(&state, &e, &mut texts).await;
    assert_eq!(fake.count(), 2);
    assert_eq!(told(&state).await["kind"], "ask");
}

#[tokio::test]
async fn events_without_a_bot_thread_and_turn_or_of_other_kinds_are_ignored() {
    let fake = FakePush::start().await;
    let state = state_with_device("notify-ignore", &format!("{}/i", fake.base)).await;
    let mut texts = HashMap::new();
    let bare = event(&state, "gate.asked", json!({"shown": "x"}), None).await;
    handle(&state, &bare, &mut texts).await;
    let other = event(&state, "tool.started", json!({}), Some((1, 2, 3))).await;
    handle(&state, &other, &mut texts).await;
    assert_eq!(fake.count(), 0);
    assert!(texts.is_empty());
}

#[tokio::test]
async fn the_watcher_ends_when_the_server_shuts_down() {
    let db = temp_db("notify-run-stop");
    let state = AppState::new(db.clone(), vault_of(&db));
    // someone must be listening for the signal to be remembered
    let _listening = state.shutting_down();
    state.begin_shutdown();
    let ended = tokio::time::timeout(std::time::Duration::from_secs(10), run(state)).await;
    assert!(ended.is_ok());
}

/// The desktop shell has no push subscription: every notice is also an event on the stream (#250).
#[tokio::test]
async fn every_notice_is_also_a_push_notice_event_for_the_desktop_shell() {
    let db = temp_db("notice-event");
    let state = AppState::new(db.clone(), vault_of(&db));
    let before = state.db().tail_seq().await.unwrap();
    notify(&state, &notice(PushKind::Ask, "要繼續嗎？")).await;
    let page = state.db().read_since(before, 10).await.unwrap();
    let e = page.iter().find(|e| e.data.kind == "push.notice").unwrap();
    let body: Value = serde_json::from_str(&e.data.body).unwrap();
    assert_eq!(
        body,
        json!({"kind": "ask", "title": "小研", "body": "要繼續嗎？", "tag": "bot-3", "url": "#/chat/3/8", "thread_id": 8})
    );
    let flow = Notice {
        thread_id: None,
        ..notice(PushKind::Done, "")
    };
    let raw: Value = serde_json::from_str(&flow.event().body).unwrap();
    assert_eq!(raw.get("thread_id"), None);
    assert_eq!(raw["body"], "");
}
