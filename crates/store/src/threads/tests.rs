//! Tests of threads and reading their events.

use crate::test_support::temp_dir;
use crate::{Db, NewBot, NewEvent};

async fn bot(db: &Db, name: &str) -> i64 {
    db.create_bot(NewBot {
        name: name.into(),
        description: String::new(),
        instructions: String::new(),
        face: anybot_core::face_from_name(name),
        pinned: true,
        sort: None,
    })
    .await
    .unwrap()
    .id
}

fn ev(thread: i64, kind: &str) -> NewEvent {
    let mut e = NewEvent::new(kind, "bot", "{}");
    e.thread_id = Some(thread);
    e
}

#[tokio::test]
async fn each_bot_gets_one_thread() {
    let db = Db::open(&temp_dir("thread-one")).unwrap();
    let b = bot(&db, "甲").await;
    let t1 = db.thread_for_bot(b).await.unwrap().unwrap();
    let t2 = db.thread_for_bot(b).await.unwrap().unwrap();
    assert_eq!(t1, t2);
    assert_eq!(t1.bot_id, b);
    assert!(db.thread_for_bot(999).await.unwrap().is_none());
    let other = bot(&db, "乙").await;
    let t3 = db.thread_for_bot(other).await.unwrap().unwrap();
    assert_ne!(t3.id, t1.id);
}

#[tokio::test]
async fn pages_skip_deltas_and_go_backwards() {
    let db = Db::open(&temp_dir("thread-page")).unwrap();
    let b = bot(&db, "甲").await;
    let t = db.thread_for_bot(b).await.unwrap().unwrap().id;
    let mut seqs = Vec::new();
    for kind in ["chat.user", "text.delta", "text.done", "chat.user"] {
        seqs.push(db.append(ev(t, kind)).await.unwrap());
    }
    let page = db.thread_page(t, u64::MAX, 10).await.unwrap();
    assert_eq!(
        page.iter().map(|e| e.seq).collect::<Vec<_>>(),
        vec![seqs[3], seqs[2], seqs[0]]
    );
    let older = db.thread_page(t, seqs[3], 1).await.unwrap();
    assert_eq!(older[0].seq, seqs[2]);
    assert_eq!(db.thread_last_seq(t).await.unwrap(), seqs[3]);
    assert_eq!(db.next_turn_id(t).await.unwrap(), 1);
}
