//! Tests of what is going on across conversations.

use proptest::prelude::*;
use serde_json::{Value, json};

use crate::test_support::temp_dir;
use crate::{Db, NewBot, NewEvent};

async fn bot(db: &Db) -> i64 {
    db.create_bot(NewBot {
        name: "甲".to_owned(),
        description: String::new(),
        instructions: String::new(),
        face: anybot_core::face_from_name("甲"),
        pinned: false,
        sort: None,
        group_id: None,
    })
    .await
    .unwrap()
    .id
}

async fn ev(db: &Db, at: (i64, i64), kind: &str, body: Value) -> u64 {
    let mut e = NewEvent::new(kind, "bot", body.to_string());
    e.bot_id = Some(at.0);
    e.thread_id = Some(at.1);
    e.turn_id = Some(1);
    db.append(e).await.unwrap()
}

async fn ask(db: &Db, bot: i64, text: &str) -> (i64, i64) {
    let at = (bot, db.create_thread(bot).await.unwrap().unwrap().id);
    ev(db, at, "chat.user", json!({ "text": text })).await;
    ev(db, at, "turn.started", json!({})).await;
    at
}

// A summary that is still being written when the turn fails ends after it, maybe at another service.
#[tokio::test]
async fn the_service_of_a_failure_is_the_one_of_the_turns_own_call() {
    let db = Db::open(&temp_dir("now-service")).unwrap();
    let at = ask(&db, bot(&db).await, "重新發文").await;
    let call = |n: i64| json!({ "provider_id": n, "error_kind": "auth_invalid" });
    ev(&db, at, "model.call", call(3)).await;
    let why = json!({ "reason": "failed", "error_kind": "auth_invalid", "message": "bad key" });
    ev(&db, at, "turn.ended", why).await;
    let mut late = call(8);
    late["purpose"] = json!("summary");
    ev(&db, at, "model.call", late).await;
    let now = db.now_threads("me", 8).await.unwrap();
    assert_eq!(now[0].status, "failed");
    assert_eq!(now[0].error.as_ref().unwrap().2, Some(3));
}

#[tokio::test]
async fn it_says_what_waits_what_works_and_how_the_rest_ended() {
    let db = Db::open(&temp_dir("now")).unwrap();
    let b = bot(&db).await;
    let done = ask(&db, b, "比較三款筆電").await;
    let said =
        json!({ "text": "看一下。整理好了：\n\n先買 A 款", "final": "整理好了：\n\n先買 A 款" });
    ev(&db, done, "text.done", said).await;
    let end = ev(&db, done, "turn.ended", json!({ "reason": "done" })).await;
    db.mark_read("me", done.1, end).await.unwrap();
    let failed = ask(&db, b, "重新發文").await;
    let call = json!({ "provider_id": 3, "error_kind": "auth_invalid" });
    ev(&db, failed, "model.call", call).await;
    let why = json!({ "reason": "failed", "error_kind": "auth_invalid", "message": "bad key" });
    ev(&db, failed, "turn.ended", why).await;
    let works = ask(&db, b, "整理名單").await;
    let waits = ask(&db, b, "寄報價單").await;
    ev(&db, waits, "loop.paused", json!({ "id": "x" })).await;
    let stopped = ask(&db, b, "算了").await;
    ev(&db, stopped, "turn.ended", json!({ "reason": "stopped" })).await;

    let now = db.now_threads("me", 8).await.unwrap();
    let seen: Vec<_> = now
        .iter()
        .map(|t| (t.thread_id, t.status.as_str(), t.unseen))
        .collect();
    let want = [
        (waits.1, "waiting", false),
        (works.1, "running", false),
        (failed.1, "failed", true),
        (done.1, "done", false),
    ];
    assert_eq!(seen, want);
    assert_eq!(now[3].line, "先買 A 款");
    assert_eq!(now[3].text, "比較三款筆電");
    let why = (
        Some("auth_invalid".to_owned()),
        "bad key".to_owned(),
        Some(3),
    );
    assert_eq!(now[2].error, Some(why));
    // only so many of what ended; what waits and works is never left out
    assert_eq!(db.now_threads("me", 0).await.unwrap().len(), 2);
}

// A message that waits for a free place is taken back before any turn read it: nothing works on it any more.
#[tokio::test]
async fn work_stopped_before_its_turn_came_is_not_running() {
    let db = Db::open(&temp_dir("now-taken-back")).unwrap();
    let b = bot(&db).await;
    let at = (b, db.create_thread(b).await.unwrap().unwrap().id);
    let said = ev(&db, at, "chat.user", json!({ "text": "整理名單" })).await;
    // taking back another message leaves it alone
    ev(
        &db,
        at,
        "interject.cancelled",
        json!({ "queue_seq": said + 7 }),
    )
    .await;
    assert_eq!(db.now_threads("me", 8).await.unwrap().len(), 1);
    ev(&db, at, "interject.cancelled", json!({ "queue_seq": said })).await;
    assert!(db.now_threads("me", 8).await.unwrap().is_empty());
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 24, ..ProptestConfig::default() })]
    // INV-now-1
    #[test]
    fn everything_that_waits_is_listed_first_and_nothing_gone_is(
        all in proptest::collection::vec((0..4u8, any::<bool>()), 0..7), keep in 0..4usize,
    ) {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async {
            let db = Db::open(&temp_dir("now-props")).unwrap();
            let b = bot(&db).await;
            let (mut waits, mut works, mut over) = (Vec::new(), Vec::new(), 0);
            for (how, gone) in &all {
                let at = ask(&db, b, "做").await;
                match how {
                    0 => { ev(&db, at, "loop.paused", json!({ "id": "x" })).await; }
                    1 => {}
                    2 => { ev(&db, at, "turn.ended", json!({ "reason": "done" })).await; }
                    _ => { ev(&db, at, "turn.ended", json!({ "reason": "failed" })).await; }
                }
                if *gone {
                    db.delete_thread(at.1).await.unwrap();
                    continue;
                }
                match how {
                    0 => waits.push(at.1),
                    1 => works.push(at.1),
                    _ => over += 1,
                }
            }
            let now = db.now_threads("me", keep).await.unwrap();
            let mut first: Vec<_> = now.iter().take(waits.len()).map(|t| t.thread_id).collect();
            first.sort_unstable();
            prop_assert_eq!(first, waits.clone());
            let mut next: Vec<_> =
                now.iter().skip(waits.len()).take(works.len()).map(|t| t.thread_id).collect();
            next.sort_unstable();
            prop_assert_eq!(next, works.clone());
            prop_assert_eq!(now.len(), waits.len() + works.len() + over.min(keep));
            Ok(())
        })?;
    }
}
