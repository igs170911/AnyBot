//! Tests of making, forking, renaming, archiving and deleting threads.

use super::{MAX_TITLE_CHARS, clean_title};
use crate::error::Error;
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

async fn say(db: &Db, thread: i64, bot: i64, text: &str) -> u64 {
    let mut e = NewEvent::new(
        "chat.user",
        "user",
        serde_json::json!({ "text": text }).to_string(),
    );
    e.thread_id = Some(thread);
    e.bot_id = Some(bot);
    db.append(e).await.unwrap()
}

async fn kinds_after(db: &Db, seq: u64) -> Vec<String> {
    let events = db.read_since(seq, 50).await.unwrap();
    events.into_iter().map(|e| e.data.kind).collect()
}

#[test]
fn titles_are_trimmed_and_an_empty_one_clears() {
    assert_eq!(clean_title("  hi  ").unwrap().as_deref(), Some("hi"));
    assert_eq!(clean_title("   ").unwrap(), None);
    assert_eq!(clean_title("").unwrap(), None);
    let longest = "字".repeat(MAX_TITLE_CHARS);
    assert_eq!(
        clean_title(&longest).unwrap().as_deref(),
        Some(longest.as_str())
    );
}

// FR-thr-11
#[test]
fn titles_too_long_or_with_several_lines_are_refused() {
    let too_long = "字".repeat(MAX_TITLE_CHARS + 1);
    assert!(matches!(clean_title(&too_long), Err(Error::BadTitle)));
    assert!(matches!(clean_title("a\nb"), Err(Error::BadTitle)));
    assert!(matches!(clean_title("a\rb"), Err(Error::BadTitle)));
    // a trailing newline is trimmed away first
    assert_eq!(clean_title("a\n").unwrap().as_deref(), Some("a"));
}

#[tokio::test]
async fn a_new_thread_is_empty_and_needs_a_live_bot() {
    let db = Db::open(&temp_dir("manage-create")).unwrap();
    let b = bot(&db, "甲").await;
    let t = db.create_thread(b).await.unwrap().unwrap();
    assert_eq!((t.bot_id, t.title(), t.forked_from), (b, "", None));
    assert!(t.archived_ms.is_none() && t.deleted_ms.is_none());
    let second = db.create_thread(b).await.unwrap().unwrap();
    assert_ne!(second.id, t.id, "each call makes another thread");
    assert!(db.create_thread(999).await.unwrap().is_none());
    db.delete_bot(b).await.unwrap();
    assert!(
        db.create_thread(b).await.unwrap().is_none(),
        "a deleted Bot gets none"
    );
}

#[tokio::test]
async fn a_fork_links_back_and_leaves_the_source_alone() {
    let db = Db::open(&temp_dir("manage-fork")).unwrap();
    let b = bot(&db, "甲").await;
    let src = db.create_thread(b).await.unwrap().unwrap().id;
    let m1 = say(&db, src, b, "one").await;
    say(&db, src, b, "two").await;
    let before = db.tail_seq().await.unwrap();
    let fork = db.fork_thread(src, m1).await.unwrap().unwrap();
    assert_ne!(fork.id, src);
    assert_eq!(fork.bot_id, b);
    let link = fork.forked_from.unwrap();
    assert_eq!((link.thread_id, link.seq), (src, m1));
    assert_eq!(kinds_after(&db, before).await, ["thread.forked"]);
    assert_eq!(
        db.thread_history(src).await.unwrap().len(),
        2,
        "source keeps both messages"
    );
}

#[tokio::test]
async fn forking_needs_a_live_source_and_one_of_its_own_events() {
    let db = Db::open(&temp_dir("manage-fork-no")).unwrap();
    let b = bot(&db, "甲").await;
    let src = db.create_thread(b).await.unwrap().unwrap().id;
    let other = db.create_thread(b).await.unwrap().unwrap().id;
    let mine = say(&db, src, b, "mine").await;
    let theirs = say(&db, other, b, "theirs").await;
    assert!(
        db.fork_thread(999, mine).await.unwrap().is_none(),
        "no such source"
    );
    assert!(
        db.fork_thread(src, theirs).await.unwrap().is_none(),
        "event of another thread"
    );
    assert!(
        db.fork_thread(src, 99_999).await.unwrap().is_none(),
        "no such event"
    );
    db.delete_thread(src).await.unwrap();
    assert!(
        db.fork_thread(src, mine).await.unwrap().is_none(),
        "deleted source"
    );
}

#[tokio::test]
async fn renaming_sets_clears_and_logs_the_title() {
    let db = Db::open(&temp_dir("manage-rename")).unwrap();
    let b = bot(&db, "甲").await;
    let t = db.create_thread(b).await.unwrap().unwrap().id;
    let before = db.tail_seq().await.unwrap();
    let named = db.rename_thread(t, "  Plans ").await.unwrap().unwrap();
    assert_eq!(named.title(), "Plans");
    db.set_auto_title(t, "Auto").await.unwrap();
    assert_eq!(
        db.get_thread(t).await.unwrap().unwrap().title(),
        "Plans",
        "custom wins"
    );
    let cleared = db.rename_thread(t, "").await.unwrap().unwrap();
    assert_eq!(cleared.title_custom, None);
    assert_eq!(cleared.title(), "Auto", "the automatic title shows again");
    assert_eq!(
        kinds_after(&db, before).await,
        ["thread.renamed", "thread.titled", "thread.renamed"]
    );
}

#[tokio::test]
async fn a_bad_title_is_refused_before_anything_is_written() {
    let db = Db::open(&temp_dir("manage-badtitle")).unwrap();
    let b = bot(&db, "甲").await;
    let t = db.create_thread(b).await.unwrap().unwrap().id;
    let before = db.tail_seq().await.unwrap();
    let out = db.rename_thread(t, "two\nlines").await;
    assert!(matches!(out, Err(Error::BadTitle)));
    assert_eq!(db.tail_seq().await.unwrap(), before);
}

#[tokio::test]
async fn changes_to_a_missing_or_deleted_thread_return_nothing() {
    let db = Db::open(&temp_dir("manage-missing")).unwrap();
    let b = bot(&db, "甲").await;
    let t = db.create_thread(b).await.unwrap().unwrap().id;
    assert!(db.rename_thread(999, "x").await.unwrap().is_none());
    assert!(db.set_auto_title(999, "x").await.unwrap().is_none());
    assert!(db.set_archived(999, true).await.unwrap().is_none());
    assert!(!db.delete_thread(999).await.unwrap());
    assert!(db.delete_thread(t).await.unwrap());
    let after = db.tail_seq().await.unwrap();
    assert!(!db.delete_thread(t).await.unwrap(), "already deleted");
    assert!(db.rename_thread(t, "x").await.unwrap().is_none());
    assert!(db.set_archived(t, true).await.unwrap().is_none());
    assert_eq!(
        db.tail_seq().await.unwrap(),
        after,
        "no events for refused changes"
    );
}

#[tokio::test]
async fn archiving_and_restoring_toggle_the_mark_and_are_logged() {
    let db = Db::open(&temp_dir("manage-archive")).unwrap();
    let b = bot(&db, "甲").await;
    let t = db.create_thread(b).await.unwrap().unwrap().id;
    let before = db.tail_seq().await.unwrap();
    assert!(
        db.set_archived(t, true)
            .await
            .unwrap()
            .unwrap()
            .archived_ms
            .is_some()
    );
    assert!(
        db.set_archived(t, false)
            .await
            .unwrap()
            .unwrap()
            .archived_ms
            .is_none()
    );
    assert_eq!(
        kinds_after(&db, before).await,
        ["thread.archived", "thread.restored"]
    );
}

#[tokio::test]
async fn a_deletion_can_be_taken_back_once_while_the_bot_is_there() {
    let db = Db::open(&temp_dir("manage-undelete")).unwrap();
    let b = bot(&db, "甲").await;
    let t = db.create_thread(b).await.unwrap().unwrap().id;
    say(&db, t, b, "kept").await;
    assert!(db.undelete_thread(t).await.unwrap().is_none(), "not gone");
    db.set_archived(t, true).await.unwrap();
    db.delete_thread(t).await.unwrap();
    let before = db.tail_seq().await.unwrap();
    let back = db.undelete_thread(t).await.unwrap().unwrap();
    assert!(back.deleted_ms.is_none());
    assert!(back.archived_ms.is_some(), "it is where it was");
    assert!(db.undelete_thread(t).await.unwrap().is_none(), "only once");
    assert_eq!(kinds_after(&db, before).await, ["thread.restored"]);
    db.delete_thread(t).await.unwrap();
    db.delete_bot(b).await.unwrap();
    assert!(db.undelete_thread(t).await.unwrap().is_none(), "no Bot");
}

// FR-act-1, FR-act-5
#[tokio::test]
async fn deleting_marks_the_thread_but_keeps_its_events_and_wakes_listeners() {
    let db = Db::open(&temp_dir("manage-delete")).unwrap();
    let b = bot(&db, "甲").await;
    let t = db.create_thread(b).await.unwrap().unwrap().id;
    say(&db, t, b, "kept").await;
    let mut rx = db.subscribe();
    assert!(db.delete_thread(t).await.unwrap());
    let seq = rx.recv().await.unwrap();
    assert_eq!(seq, db.tail_seq().await.unwrap());
    assert!(
        db.get_thread(t)
            .await
            .unwrap()
            .unwrap()
            .deleted_ms
            .is_some()
    );
    assert_eq!(
        db.thread_history(t).await.unwrap().len(),
        2,
        "message and the delete record"
    );
}

#[tokio::test]
async fn a_bot_keeps_one_conversation_per_asker_until_it_is_deleted() {
    let db = Db::open(&temp_dir("asked-thread")).unwrap();
    let (a, b, c) = (
        bot(&db, "甲").await,
        bot(&db, "乙").await,
        bot(&db, "丙").await,
    );
    let first = db.asked_thread(b, a, "@甲".into()).await.unwrap().unwrap();
    assert_eq!(first.title(), "@甲");
    let again = db.asked_thread(b, a, "@甲".into()).await.unwrap().unwrap();
    assert_eq!(again.id, first.id);
    let other = db.asked_thread(b, c, "@丙".into()).await.unwrap().unwrap();
    assert_ne!(other.id, first.id, "each asker has its own");
    db.delete_thread(first.id).await.unwrap();
    let fresh = db.asked_thread(b, a, "@甲".into()).await.unwrap().unwrap();
    assert_ne!(fresh.id, first.id);
    assert!(
        db.asked_thread(9999, a, "@甲".into())
            .await
            .unwrap()
            .is_none()
    );
}

// INV-ask-1
#[tokio::test]
async fn create_titled_thread_makes_isolated_threads_without_touching_asked_thread() {
    let db = Db::open(&temp_dir("titled-thread")).unwrap();
    let (a, b) = (bot(&db, "甲").await, bot(&db, "乙").await);
    let iso1 = db
        .create_titled_thread(b, "@甲：查第一件事\n第二行".into())
        .await
        .unwrap()
        .unwrap();
    let iso2 = db
        .create_titled_thread(b, "@甲：查第二件事".into())
        .await
        .unwrap()
        .unwrap();
    assert_ne!(iso1.id, iso2.id);
    assert_eq!(iso1.title(), "@甲：查第一件事 第二行");
    let shared = db.asked_thread(b, a, "@甲".into()).await.unwrap().unwrap();
    assert_ne!(shared.id, iso1.id);
    assert_ne!(shared.id, iso2.id);
    assert_eq!(
        db.asked_thread(b, a, "@甲".into())
            .await
            .unwrap()
            .unwrap()
            .id,
        shared.id
    );
    assert!(
        db.create_titled_thread(9999, "x".into())
            .await
            .unwrap()
            .is_none()
    );
}
