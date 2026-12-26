//! Tests of the conversations that work in a project folder.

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
        group_id: None,
    })
    .await
    .unwrap()
    .id
}

async fn folders(db: &Db) -> Vec<(i64, String)> {
    let rows = db.project_threads(50, "d").await.unwrap();
    rows.into_iter()
        .map(|r| (r.thread.id, r.thread.project_dir.unwrap()))
        .collect()
}

#[tokio::test]
async fn a_thread_keeps_its_project_and_a_plain_one_has_none() {
    let db = Db::open(&temp_dir("project-keep")).unwrap();
    let b = bot(&db, "寫手").await;
    let plain = db.create_thread(b).await.unwrap().unwrap();
    let t = db.create_project_thread(b, "/p/one".into()).await.unwrap();
    let t = t.unwrap();
    assert_eq!(t.project_dir.as_deref(), Some("/p/one"));
    assert_eq!(
        db.thread_project(t.id).await.unwrap().as_deref(),
        Some("/p/one")
    );
    assert_eq!(db.thread_project(plain.id).await.unwrap(), None);
    assert_eq!(db.thread_project(9999).await.unwrap(), None);
    assert!(
        db.create_project_thread(9999, "/p".into())
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(folders(&db).await, [(t.id, "/p/one".to_owned())]);
}

#[tokio::test]
async fn a_fork_stays_in_the_project() {
    let db = Db::open(&temp_dir("project-fork")).unwrap();
    let b = bot(&db, "寫手").await;
    let t = db
        .create_project_thread(b, "/p/one".into())
        .await
        .unwrap()
        .unwrap();
    let mut e = NewEvent::new("chat.user", "user", r#"{"text":"hi"}"#.to_owned());
    e.thread_id = Some(t.id);
    let seq = db.append(e).await.unwrap();
    let fork = db.fork_thread(t.id, seq).await.unwrap().unwrap();
    assert_eq!(fork.project_dir.as_deref(), Some("/p/one"));
}

#[tokio::test]
async fn archived_deleted_and_lost_ones_are_not_listed() {
    let db = Db::open(&temp_dir("project-list")).unwrap();
    let (a, b) = (bot(&db, "甲").await, bot(&db, "乙").await);
    let mut ids = Vec::new();
    for (bot, dir) in [(a, "/p/1"), (a, "/p/2"), (a, "/p/2"), (b, "/p/3")] {
        let t = db.create_project_thread(bot, dir.into()).await.unwrap();
        ids.push(t.unwrap().id);
    }
    assert_eq!(db.bot_projects(a).await.unwrap(), ["/p/1", "/p/2"]);
    db.set_archived(ids[1], true).await.unwrap();
    db.delete_thread(ids[0]).await.unwrap();
    db.delete_bot(b).await.unwrap();
    assert_eq!(folders(&db).await, [(ids[2], "/p/2".to_owned())]);
    assert_eq!(db.bot_projects(a).await.unwrap(), ["/p/2"]);
}

#[tokio::test]
async fn a_project_is_left_once_its_last_conversation_is_long_deleted() {
    let db = Db::open(&temp_dir("project-left")).unwrap();
    let b = bot(&db, "寫手").await;
    let mut ids = Vec::new();
    for dir in ["/p/one", "/p/one", "/p/two", "/p/three"] {
        let t = db.create_project_thread(b, dir.into()).await.unwrap();
        ids.push(t.unwrap().id);
    }
    db.delete_thread(ids[0]).await.unwrap();
    db.delete_thread(ids[2]).await.unwrap();
    let (none, later) = (Vec::<String>::new(), i64::MAX - 1);
    assert_eq!(db.left_projects(1_000).await.unwrap(), none, "just deleted");
    assert_eq!(db.left_projects(later).await.unwrap(), ["/p/two"]);
}

#[tokio::test]
async fn each_project_has_one_command_that_can_be_changed_and_taken_away() {
    let db = Db::open(&temp_dir("project-check")).unwrap();
    let set = |dir: &str, c: &str| db.set_project_check(dir.to_owned(), c.to_owned());
    let of = |dir: &str| db.project_check(dir.to_owned());
    assert_eq!(of("/p/one").await.unwrap(), None);
    set("/p/one", "npm test").await.unwrap();
    set("/p/two", "make").await.unwrap();
    set("/p/one", "npm run check").await.unwrap();
    assert_eq!(of("/p/one").await.unwrap().unwrap(), "npm run check");
    set("/p/one", "").await.unwrap();
    assert_eq!(of("/p/one").await.unwrap(), None);
    assert_eq!(of("/p/two").await.unwrap().unwrap(), "make");
}
