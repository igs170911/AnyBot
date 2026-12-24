//! Tests of what a workflow's events tell people (FR-wf-8, 9, 15, 16; FR-sch-10, 11, 17, 18).

use anybot_core::Lang;
use anybot_store::NewEvent;
use serde_json::{Value, json};

use super::*;
use crate::test_push::{FakePush, sub_for};
use crate::test_support::{temp_db, vault_of};

fn graph() -> String {
    json!({ "nodes": [
        { "id": 1, "type": "trigger", "on": "schedule" },
        { "id": 2, "type": "bot", "bot": 4, "task": "找新聞" },
        { "id": 3, "type": "approve", "prompt": "要寄出嗎？\n細節" }
    ], "edges": [{ "from": 1, "to": 2 }, { "from": 2, "to": 3 }] })
    .to_string()
}

async fn rig(name: &str) -> (AppState, i64) {
    let db = temp_db(name);
    let state = AppState::new(db.clone(), vault_of(&db));
    let f = db.create_flow("晨報", &graph()).await.unwrap();
    (state, f.id)
}

async fn ev(state: &AppState, kind: &str, body: Value) -> Event {
    let seq = state
        .db()
        .append(NewEvent::new(kind, "flow", body.to_string()))
        .await
        .unwrap();
    let page = state.db().read_since(seq - 1, 1).await.unwrap();
    page.into_iter().next().unwrap()
}

async fn new_run(state: &AppState, flow: i64, by: &str) -> i64 {
    let e = ev(
        state,
        "flow.run",
        json!({ "flow_id": flow, "state": "running", "by": by }),
    )
    .await;
    i64::try_from(e.seq).unwrap()
}

async fn told(state: &AppState, e: &Event) -> Option<(PushKind, String, String, String)> {
    let n = notice_for(state, e).await?;
    let p: Value = serde_json::from_slice(&n.payload(Lang::ZhTw)).unwrap();
    let s = |k: &str| p[k].as_str().unwrap().to_owned();
    assert_eq!(s("title"), "晨報");
    Some((n.kind, s("body"), s("url"), s("tag")))
}

// FR-wf-8
#[tokio::test]
async fn a_card_waiting_for_the_person_asks_with_its_question() {
    let (state, flow) = rig("push-flow-wait").await;
    let run = new_run(&state, flow, "manual").await;
    let e = ev(
        &state,
        "flow.step",
        json!({ "run_id": run, "node": 3, "state": "waiting" }),
    )
    .await;
    let (kind, body, url, tag) = told(&state, &e).await.unwrap();
    assert!(matches!(kind, PushKind::Approve));
    assert_eq!(body, "等你確認：要寄出嗎？");
    assert_eq!(url, format!("#/automation/{flow}"));
    assert_eq!(tag, format!("flow-{flow}"));
    let running = ev(
        &state,
        "flow.step",
        json!({ "run_id": run, "node": 2, "state": "running" }),
    )
    .await;
    assert!(notice_for(&state, &running).await.is_none());
}

// FR-wf-16, FR-sch-11, FR-sch-18
#[tokio::test]
async fn a_failed_run_says_at_which_step_and_why_in_words() {
    let (state, flow) = rig("push-flow-failed").await;
    let run = new_run(&state, flow, "schedule").await;
    ev(
        &state,
        "flow.step",
        json!({ "run_id": run, "node": 2, "state": "failed",
        "why": "@i18n:{\"code\":\"flow_bot_gone\",\"params\":{}}" }),
    )
    .await;
    let e = ev(
        &state,
        "flow.run",
        json!({ "run_id": run, "flow_id": flow, "state": "failed",
        "why": "@i18n:{\"code\":\"flow_bot_gone\",\"params\":{}}" }),
    )
    .await;
    let (kind, body, ..) = told(&state, &e).await.unwrap();
    assert!(matches!(kind, PushKind::Done));
    assert!(body.starts_with("失敗了，停在第 1 步："), "{body}");
    assert!(!body.contains("@i18n"), "{body}");
}

// FR-wf-15
#[tokio::test]
async fn a_run_refused_for_a_full_line_is_told() {
    let (state, flow) = rig("push-flow-refused").await;
    let e = ev(
        &state,
        "flow.run",
        json!({ "flow_id": flow, "state": "refused", "by": "webhook" }),
    )
    .await;
    let (_, body, ..) = told(&state, &e).await.unwrap();
    assert_eq!(body, "排隊滿了，這次沒跑");
}

// FR-sch-17
#[tokio::test]
async fn a_scheduled_answer_is_told_once_and_not_when_it_did_not_change() {
    let (state, flow) = rig("push-flow-done").await;
    let run = new_run(&state, flow, "schedule").await;
    ev(
        &state,
        "flow.step",
        json!({ "run_id": run, "node": 2, "state": "running", "thread_id": 77 }),
    )
    .await;
    ev(
        &state,
        "flow.step",
        json!({ "run_id": run, "node": 2, "state": "done", "output": "## 三則新聞\n細節" }),
    )
    .await;
    let done = ev(
        &state,
        "flow.run",
        json!({ "run_id": run, "flow_id": flow, "state": "done" }),
    )
    .await;
    let (_, body, url, _) = told(&state, &done).await.unwrap();
    assert_eq!((body.as_str(), url.as_str()), ("三則新聞", "#/chat/4/77"));
    let same = ev(
        &state,
        "flow.run",
        json!({ "run_id": run, "flow_id": flow, "state": "done", "unchanged": true }),
    )
    .await;
    assert!(notice_for(&state, &same).await.is_none());
    // a run the person started says nothing when done: they are watching
    let mine = new_run(&state, flow, "manual").await;
    let done = ev(
        &state,
        "flow.run",
        json!({ "run_id": mine, "flow_id": flow, "state": "done" }),
    )
    .await;
    assert!(notice_for(&state, &done).await.is_none());
    // the Bot's own turn in that conversation is not told on its own
    assert!(state.db().thread_in_flow(77).await.unwrap());
}

// FR-sch-10
#[tokio::test]
async fn a_schedule_paused_by_itself_is_told_and_one_paused_by_hand_is_not() {
    let (state, flow) = rig("push-flow-paused").await;
    let why = "@i18n:{\"code\":\"flow_failed_twice\",\"params\":{\"name\":\"晨報\",\"n\":\"2\",\"why\":\"逾時\"}}";
    let e = ev(
        &state,
        "flow.schedule",
        json!({ "flow_id": flow, "paused": true, "why": why }),
    )
    .await;
    let (_, body, ..) = told(&state, &e).await.unwrap();
    assert_eq!(body, "「晨報」連續失敗 2 次，先暫停了。最近一次：逾時");
    let hand = ev(
        &state,
        "flow.schedule",
        json!({ "flow_id": flow, "paused": true }),
    )
    .await;
    assert!(notice_for(&state, &hand).await.is_none());
}

// FR-wf-9
#[tokio::test]
async fn an_output_cards_notice_reaches_the_devices() {
    let (state, flow) = rig("push-flow-notice").await;
    let fake = FakePush::start().await;
    state
        .db()
        .create_device("dev1".into(), "手機".into(), String::new(), "hash".into())
        .await
        .unwrap();
    state
        .db()
        .put_push_sub(sub_for("dev1", &format!("{}/n", fake.base)))
        .await
        .unwrap();
    let e = ev(
        &state,
        "flow.notice",
        json!({ "flow_id": flow, "text": "晨報寫好了" }),
    )
    .await;
    let (_, body, ..) = told(&state, &e).await.unwrap();
    assert_eq!(body, "晨報寫好了");
    handle(&state, &e).await;
    assert_eq!(fake.count(), 1);
}

// FR-wf-15, FR-sch-11: what a workflow says by itself is sent as it is, and what nobody is told about stays quiet
#[tokio::test]
async fn a_workflows_own_words_are_sent_and_quiet_events_are_not() {
    let (state, flow) = rig("push-flow-words").await;
    let said = json!({ "flow_id": flow, "text": "x".repeat(300) });
    let e = ev(&state, "flow.notice", said).await;
    let (kind, body, url, _) = told(&state, &e).await.unwrap();
    assert!(matches!(kind, PushKind::Done));
    assert_eq!((body.len(), url), (200, format!("#/automation/{flow}")));
    // a workflow deleted meanwhile has no name left
    let e = ev(
        &state,
        "flow.notice",
        json!({ "flow_id": 999, "text": "a" }),
    )
    .await;
    assert_eq!(notice_for(&state, &e).await.unwrap().title, "AnyBot");
    let quiet = [
        ("flow.changed", json!({ "flow_id": flow })),
        ("flow.schedule", json!({ "flow_id": flow, "paused": false })),
        ("flow.run", json!({ "flow_id": flow, "state": "running" })),
        ("flow.run", json!({ "run_id": 999, "state": "failed" })),
        (
            "flow.step",
            json!({ "run_id": 999, "node": 3, "state": "waiting" }),
        ),
    ];
    for (kind, body) in quiet {
        let e = ev(&state, kind, body.clone()).await;
        assert!(notice_for(&state, &e).await.is_none(), "{kind} {body}");
    }
}
