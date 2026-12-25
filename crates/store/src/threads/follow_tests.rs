//! Tests of the times conversations come back at, read from the events.

use proptest::prelude::*;
use serde_json::json;

use crate::test_support::temp_dir;
use crate::{Db, NewBot, NewEvent};

async fn thread(db: &Db) -> i64 {
    let name = format!("b{}", db.tail_seq().await.unwrap());
    let bot = NewBot {
        name,
        description: String::new(),
        instructions: String::new(),
        face: anybot_core::face_from_name("a"),
        pinned: false,
        sort: None,
        group_id: None,
    };
    let bot = db.create_bot(bot).await.unwrap().id;
    db.create_thread(bot).await.unwrap().unwrap().id
}

async fn add(db: &Db, thread: i64, kind: &str, body: serde_json::Value) -> u64 {
    let mut e = NewEvent::new(kind, "bot", body.to_string());
    e.thread_id = Some(thread);
    db.append(e).await.unwrap()
}

async fn set(db: &Db, thread: i64, why: &str, due: i64) -> u64 {
    let b = json!({ "why": why, "due_ms": due });
    add(db, thread, "follow.set", b).await
}

async fn open(db: &Db) -> Vec<(i64, String, i64)> {
    let all = db.pending_follows().await.unwrap();
    all.into_iter()
        .map(|f| (f.thread_id, f.why, f.due_ms))
        .collect()
}

// INV-follow-1
#[tokio::test]
async fn the_newest_time_counts_and_a_retry_is_over_once_something_happened() {
    let db = Db::open(&temp_dir("follow-open")).unwrap();
    let one = thread(&db).await;
    let two = thread(&db).await;
    set(&db, one, "check", 500).await;
    set(&db, one, "check", 900).await;
    set(&db, two, "retry", 100).await;
    let check = (one, "check".to_owned(), 900);
    assert_eq!(
        open(&db).await,
        [(two, "retry".to_owned(), 100), check.clone()]
    );
    add(&db, two, "chat.user", json!({ "text": "x" })).await;
    add(&db, one, "turn.started", json!({})).await;
    assert_eq!(open(&db).await, [check], "a look stays through a turn");
    let over = json!({ "why": "check", "by": "due" });
    add(&db, one, "follow.ended", over).await;
    assert!(open(&db).await.is_empty());
    set(&db, one, "check", 1).await;
    db.delete_thread(one).await.unwrap();
    assert!(
        open(&db).await.is_empty(),
        "a deleted one does not come back"
    );
}

#[tokio::test]
async fn a_question_of_another_bot_is_told_from_one_of_the_person() {
    let db = Db::open(&temp_dir("follow-asked")).unwrap();
    let t = 1;
    assert!(!db.answers_another(t).await.unwrap());
    let asked = json!({ "text": "x", "asked_by": { "bot_id": 2 } });
    add(&db, t, "chat.user", asked).await;
    assert!(db.answers_another(t).await.unwrap());
    add(&db, t, "chat.user", json!({ "text": "y" })).await;
    assert!(!db.asked_by_a_bot(t).await.unwrap());
    let run = json!({ "flow_id": 7, "run_id": 1, "thread_id": 3 });
    add(&db, 3, "flow.repair", run).await;
    assert!(db.last_flow_repair(7).await.unwrap().is_some());
    assert!(db.last_flow_repair(8).await.unwrap().is_none());
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 24, ..ProptestConfig::default() })]
    // INV-follow-1: whatever the order, a conversation has at most one time of a kind, and it is the last one set
    #[test]
    fn at_most_one_time_of_a_kind_is_open(ops in prop::collection::vec(0..4_i64, 1..12)) {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async {
            let db = Db::open(&temp_dir("follow-props")).unwrap();
            let t = thread(&db).await;
            let (mut check, mut retry) = (None, None);
            for (at, op) in (0..).zip(ops) {
                match op {
                    0 => { set(&db, t, "check", at).await; check = Some(at); }
                    1 => { set(&db, t, "retry", at).await; retry = Some(at); }
                    2 => { add(&db, t, "follow.ended", json!({ "why": "check", "by": "bot" })).await; check = None; }
                    _ => { add(&db, t, "turn.started", json!({})).await; retry = None; }
                }
            }
            let mut want: Vec<_> = check.map(|d| (t, "check".to_owned(), d)).into_iter()
                .chain(retry.map(|d| (t, "retry".to_owned(), d))).collect();
            want.sort_by_key(|w| w.2);
            assert_eq!(open(&db).await, want);
        });
    }
}
