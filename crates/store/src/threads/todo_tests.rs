//! Tests of work that is written down but not begun.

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

async fn ev(db: &Db, thread: i64, kind: &str, body: Value) -> u64 {
    let mut e = NewEvent::new(kind, "bot", body.to_string());
    e.bot_id = Some(1);
    e.thread_id = Some(thread);
    e.turn_id = Some(1);
    db.append(e).await.unwrap()
}

async fn todo(db: &Db) -> Vec<i64> {
    let all = db.todo_threads().await.unwrap();
    all.iter().map(|t| t.thread_id).collect()
}

#[tokio::test]
async fn what_is_written_down_waits_with_its_words_and_project() {
    let db = Db::open(&temp_dir("todo")).unwrap();
    let b = bot(&db).await;
    assert!(
        db.create_todo(99, None, "x".into())
            .await
            .unwrap()
            .is_none()
    );
    let made = db
        .create_todo(b, Some("/p/shop".into()), "修登入頁".into())
        .await
        .unwrap()
        .unwrap();
    // other windows hear of it
    let heard = db.thread_events_of_kind(made.id, "thread.planned", 0, 99);
    assert_eq!(heard.await.unwrap().len(), 1);
    let all = db.todo_threads().await.unwrap();
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].text, "修登入頁");
    assert!(!all[0].begun);
    assert_eq!(all[0].project_dir.as_deref(), Some("/p/shop"));
    // sent: it is work now
    ev(&db, made.id, "chat.user", json!({ "text": "修登入頁" })).await;
    assert!(todo(&db).await.is_empty());
    assert_eq!(db.now_threads("me", 8).await.unwrap()[0].status, "running");
}

#[tokio::test]
async fn work_that_was_stopped_and_put_back_says_so() {
    let db = Db::open(&temp_dir("todo-back")).unwrap();
    let b = bot(&db).await;
    let t = db.create_thread(b).await.unwrap().unwrap().id;
    let said = ev(&db, t, "chat.user", json!({ "text": "整理名單" })).await;
    db.set_draft(t, "接著做").await.unwrap();
    assert!(todo(&db).await.is_empty());
    ev(&db, t, "interject.cancelled", json!({ "queue_seq": said })).await;
    let back = db.todo_threads().await.unwrap();
    assert_eq!((back[0].thread_id, back[0].begun), (t, true));
}

// Opening a Bot on a device that never did shows its conversation, not the work kept for later.
#[tokio::test]
async fn work_kept_for_later_does_not_hide_the_conversation() {
    let db = Db::open(&temp_dir("todo-open")).unwrap();
    let b = bot(&db).await;
    let talk = db.create_thread(b).await.unwrap().unwrap().id;
    ev(&db, talk, "chat.user", json!({ "text": "你好" })).await;
    let later = db.create_todo(b, None, "改天做".into()).await.unwrap();
    assert_eq!(db.thread_for_bot(b).await.unwrap().unwrap().id, talk);
    db.delete_thread(talk).await.unwrap();
    assert_eq!(db.thread_for_bot(b).await.unwrap(), later);
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 24, ..ProptestConfig::default() })]
    // INV-now-2
    #[test]
    fn a_conversation_is_in_one_column_at_most(
        all in proptest::collection::vec((0..6u8, 0..3u8, 0..3u8), 0..8),
    ) {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async {
            let db = Db::open(&temp_dir("todo-props")).unwrap();
            let b = bot(&db).await;
            let mut want = Vec::new();
            for (how, words, gone) in all {
                let t = db.create_thread(b).await.unwrap().unwrap().id;
                let draft = ["", " \n", "做這件"][usize::from(words)];
                db.set_draft(t, draft).await.unwrap();
                if how > 0 {
                    ev(&db, t, "chat.user", json!({ "text": "做" })).await;
                    ev(&db, t, "turn.started", json!({})).await;
                }
                match how {
                    2 => { ev(&db, t, "loop.paused", json!({ "id": "x" })).await; }
                    3 => { ev(&db, t, "turn.ended", json!({ "reason": "done" })).await; }
                    4 => { ev(&db, t, "turn.ended", json!({ "reason": "failed" })).await; }
                    5 => { ev(&db, t, "turn.ended", json!({ "reason": "stopped" })).await; }
                    _ => {}
                }
                match gone {
                    1 => { db.delete_thread(t).await.unwrap(); }
                    2 => { db.set_archived(t, true).await.unwrap(); }
                    _ if words == 2 && (how == 0 || how == 5) => want.insert(0, t),
                    _ => {}
                }
            }
            let got = todo(&db).await;
            prop_assert_eq!(&got, &want);
            let now = db.now_threads("me", 99).await.unwrap();
            prop_assert!(now.iter().all(|n| !got.contains(&n.thread_id)));
            Ok(())
        })?;
    }
}
