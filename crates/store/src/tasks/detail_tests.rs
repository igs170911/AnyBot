//! Tests of a task's steps: what each touched, how it ended, the excerpt and the step cap.

use serde_json::{Value, json};

use super::{EXCERPT, MAX_STEPS, target_of};
use crate::test_support::temp_dir;
use crate::{Db, NewEvent};

async fn ev(db: &Db, thread: i64, kind: &str, body: Value) -> u64 {
    let mut e = NewEvent::new(kind, "bot", body.to_string());
    e.bot_id = Some(1);
    e.thread_id = Some(thread);
    e.turn_id = Some(1);
    db.append(e).await.unwrap()
}

async fn start(db: &Db, thread: i64, text: &str) -> i64 {
    let id = ev(db, thread, "chat.user", json!({ "text": text })).await;
    ev(db, thread, "turn.started", json!({})).await;
    i64::try_from(id).unwrap()
}

async fn call(db: &Db, thread: i64, id: &str, name: &str, args: Value) -> u64 {
    let body = json!({ "id": id, "name": name, "kind": "run", "args": args });
    ev(db, thread, "tool.call", body).await
}

#[test]
fn the_target_is_the_first_known_argument_cut_to_300_characters() {
    assert_eq!(target_of(&json!({ "path": "/a", "command": "ls" })), "/a");
    assert_eq!(target_of(&json!({ "command": "ls" })), "ls");
    assert_eq!(target_of(&json!({ "url": "http://x" })), "http://x");
    assert_eq!(target_of(&json!({ "other": "x" })), "");
    assert_eq!(target_of(&json!({ "path": 5 })), "", "only text counts");
    assert_eq!(target_of(&Value::Null), "");
    let long = "字".repeat(500);
    assert_eq!(target_of(&json!({ "query": long })).chars().count(), 300);
}

#[tokio::test]
async fn an_unknown_task_has_no_detail() {
    let db = Db::open(&temp_dir("detail-none")).unwrap();
    assert!(db.task_detail(12).await.unwrap().is_none());
}

#[tokio::test]
async fn a_call_without_a_finish_is_still_running() {
    let db = Db::open(&temp_dir("detail-running")).unwrap();
    let t = start(&db, 10, "go").await;
    let seq = call(&db, 10, "1", "shell", json!({ "command": "sleep 99" })).await;
    let d = db.task_detail(t).await.unwrap().unwrap();
    assert_eq!(d.steps.len(), 1);
    let s = &d.steps[0];
    assert_eq!(
        (s.seq, s.name.as_str(), s.outcome.as_str()),
        (i64::try_from(seq).unwrap(), "shell", "running")
    );
    assert_eq!(
        (s.target.as_str(), s.kind.as_deref(), s.duration_ms),
        ("sleep 99", Some("run"), None)
    );
    assert!(!d.truncated);
}

#[tokio::test]
async fn a_finish_fills_in_outcome_duration_and_a_cut_excerpt() {
    let db = Db::open(&temp_dir("detail-finish")).unwrap();
    let t = start(&db, 10, "go").await;
    call(&db, 10, "1", "shell", json!({ "command": "ls" })).await;
    call(&db, 10, "2", "shell", json!({ "command": "rm x" })).await;
    let out = "x".repeat(EXCERPT + 50);
    ev(
        &db,
        10,
        "tool.finished",
        json!({ "id": "1", "text": out, "duration_ms": 12 }),
    )
    .await;
    ev(
        &db,
        10,
        "tool.finished",
        json!({ "id": "2", "outcome": "denied" }),
    )
    .await;
    ev(
        &db,
        10,
        "tool.finished",
        json!({ "id": "unknown", "outcome": "failed" }),
    )
    .await;
    let d = db.task_detail(t).await.unwrap().unwrap();
    assert_eq!(d.steps[0].outcome, "done", "no outcome given means done");
    assert_eq!(d.steps[0].duration_ms, Some(12));
    assert_eq!(d.steps[0].excerpt.chars().count(), EXCERPT);
    assert_eq!(d.steps[1].outcome, "denied");
    assert_eq!(d.steps[1].excerpt, "");
    assert_eq!(d.steps.len(), 2, "a finish with no call adds no step");
}

#[tokio::test]
async fn a_call_with_missing_fields_gets_a_placeholder_name_and_no_target() {
    let db = Db::open(&temp_dir("detail-odd")).unwrap();
    let t = start(&db, 10, "go").await;
    ev(&db, 10, "tool.call", json!({ "id": "1" })).await;
    let d = db.task_detail(t).await.unwrap().unwrap();
    assert_eq!(
        (d.steps[0].name.as_str(), d.steps[0].target.as_str()),
        ("?", "")
    );
    assert_eq!(d.steps[0].kind, None);
}

#[tokio::test]
async fn a_task_shows_only_the_steps_before_the_next_task_of_its_thread() {
    let db = Db::open(&temp_dir("detail-split")).unwrap();
    let first = start(&db, 10, "first").await;
    call(&db, 10, "1", "read", json!({ "path": "one" })).await;
    let second = start(&db, 10, "second").await;
    call(&db, 10, "2", "read", json!({ "path": "two" })).await;
    start(&db, 11, "elsewhere").await;
    call(&db, 11, "3", "read", json!({ "path": "three" })).await;
    let d1 = db.task_detail(first).await.unwrap().unwrap();
    let d2 = db.task_detail(second).await.unwrap().unwrap();
    assert_eq!(
        d1.steps
            .iter()
            .map(|s| s.target.as_str())
            .collect::<Vec<_>>(),
        ["one"]
    );
    assert_eq!(
        d2.steps
            .iter()
            .map(|s| s.target.as_str())
            .collect::<Vec<_>>(),
        ["two"]
    );
    assert_eq!(d1.task.id, first);
}

#[tokio::test]
async fn very_long_tasks_are_cut_at_the_most_steps_shown() {
    let db = Db::open(&temp_dir("detail-cap")).unwrap();
    let t = start(&db, 10, "busy").await;
    let raw = rusqlite::Connection::open(db.path()).unwrap();
    let tx = raw.unchecked_transaction().unwrap();
    for i in 0..=MAX_STEPS {
        let body = json!({ "id": i.to_string(), "name": "n" }).to_string();
        tx.execute(
            "INSERT INTO events (at_ms, thread_id, bot_id, kind, actor, body, v)
             VALUES (1, 10, 1, 'tool.call', 'bot', ?1, 1)",
            [body],
        )
        .unwrap();
    }
    tx.commit().unwrap();
    let d = db.task_detail(t).await.unwrap().unwrap();
    assert_eq!(d.steps.len(), MAX_STEPS);
    assert!(d.truncated);
}
