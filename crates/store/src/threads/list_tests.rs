//! Tests of listing threads, unread marks per device, and the latest message of each Bot.

use crate::test_support::temp_dir;
use crate::{BotState, Db, NewBot, NewEvent, ThreadNeed};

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

async fn say(db: &Db, thread: i64, kind: &str, body: &str) -> u64 {
    let mut e = NewEvent::new(kind, "bot", body);
    e.thread_id = Some(thread);
    db.append(e).await.unwrap()
}

async fn text(db: &Db, thread: i64, kind: &str, text: &str) -> u64 {
    say(
        db,
        thread,
        kind,
        &serde_json::json!({ "text": text }).to_string(),
    )
    .await
}

async fn device(db: &Db, id: &str) {
    db.create_device(id.into(), id.into(), "ua".into(), format!("h-{id}"))
        .await
        .unwrap();
}

/// The Bots whose dot says there is a reply `device` has not read.
async fn with_unread(db: &Db, device: &str) -> Vec<i64> {
    let all = db.bot_states(device).await.unwrap();
    let unread = |s: &&BotState| s.need == ThreadNeed::Unread;
    all.iter().filter(unread).map(|s| s.bot_id).collect()
}

#[tokio::test]
async fn a_bots_activity_is_its_latest_message_first_line() {
    let db = Db::open(&temp_dir("tlist-activity")).unwrap();
    let (a, b, quiet) = (
        bot(&db, "甲").await,
        bot(&db, "乙").await,
        bot(&db, "丙").await,
    );
    let ta = db.thread_for_bot(a).await.unwrap().unwrap().id;
    let tb = db.thread_for_bot(b).await.unwrap().unwrap().id;
    db.thread_for_bot(quiet).await.unwrap();
    text(&db, ta, "chat.user", "old question").await;
    text(&db, ta, "text.done", "  first line\nsecond line").await;
    text(&db, ta, "text.delta", "ignored partial").await;
    // blank lines before the words do not make the preview empty
    text(&db, ta, "text.done", "\n\n  after blanks\nmore").await;
    assert_eq!(db.bot_activity().await.unwrap()[0].line, "after blanks");
    text(&db, ta, "text.done", "  first line\nsecond line").await;
    text(&db, tb, "chat.user", "hello").await;
    let mut got = db.bot_activity().await.unwrap();
    got.sort_by_key(|g| g.bot_id);
    assert_eq!(got.len(), 2, "a Bot with no message has no activity");
    assert_eq!((got[0].bot_id, got[0].line.as_str()), (a, "first line"));
    assert_eq!((got[1].bot_id, got[1].line.as_str()), (b, "hello"));
    assert!(got[0].at_ms > 0);
}

#[tokio::test]
async fn activity_skips_deleted_threads_and_an_empty_reply_is_an_empty_line() {
    let db = Db::open(&temp_dir("tlist-activity-odd")).unwrap();
    let a = bot(&db, "甲").await;
    let t1 = db.thread_for_bot(a).await.unwrap().unwrap().id;
    text(&db, t1, "chat.user", "from the live thread").await;
    let t2 = db.create_thread(a).await.unwrap().unwrap().id;
    text(&db, t2, "chat.user", "from the doomed thread").await;
    assert_eq!(
        db.bot_activity().await.unwrap()[0].line,
        "from the doomed thread"
    );
    db.delete_thread(t2).await.unwrap();
    assert_eq!(
        db.bot_activity().await.unwrap()[0].line,
        "from the live thread"
    );
    // (a body that is not JSON can no longer be stored: events are checked)
    text(&db, t1, "text.done", "").await;
    assert_eq!(
        db.bot_activity().await.unwrap()[0].line,
        "",
        "no text means an empty line"
    );
}

#[tokio::test]
async fn a_reply_is_unread_until_the_device_marks_it_read() {
    let db = Db::open(&temp_dir("tlist-unread")).unwrap();
    let a = bot(&db, "甲").await;
    let t = db.thread_for_bot(a).await.unwrap().unwrap().id;
    device(&db, "phone").await;
    device(&db, "laptop").await;
    let reply = text(&db, t, "text.done", "answer").await;
    assert_eq!(with_unread(&db, "phone").await, [a]);
    assert_eq!(
        with_unread(&db, "stranger").await,
        [a],
        "an unknown device has read nothing"
    );
    db.mark_read("phone", t, reply).await.unwrap();
    assert!(with_unread(&db, "phone").await.is_empty());
    assert_eq!(
        with_unread(&db, "laptop").await,
        [a],
        "reading is per device"
    );
    text(&db, t, "text.done", "another").await;
    assert_eq!(with_unread(&db, "phone").await, [a]);
}

#[tokio::test]
async fn archived_and_deleted_threads_do_not_count_as_unread() {
    let db = Db::open(&temp_dir("tlist-unread-gone")).unwrap();
    let a = bot(&db, "甲").await;
    let t = db.thread_for_bot(a).await.unwrap().unwrap().id;
    device(&db, "phone").await;
    text(&db, t, "text.done", "answer").await;
    db.set_archived(t, true).await.unwrap();
    assert!(with_unread(&db, "phone").await.is_empty());
    db.set_archived(t, false).await.unwrap();
    assert_eq!(with_unread(&db, "phone").await, [a]);
    db.delete_thread(t).await.unwrap();
    assert!(with_unread(&db, "phone").await.is_empty());
}

#[tokio::test]
async fn the_read_mark_never_goes_backwards() {
    let db = Db::open(&temp_dir("tlist-mark")).unwrap();
    let a = bot(&db, "甲").await;
    let t = db.thread_for_bot(a).await.unwrap().unwrap().id;
    device(&db, "phone").await;
    let floor = db.read_mark("phone", t).await.unwrap();
    db.mark_read("phone", t, floor + 40).await.unwrap();
    db.mark_read("phone", t, floor + 25).await.unwrap();
    assert_eq!(db.read_mark("phone", t).await.unwrap(), floor + 40);
    db.mark_read("phone", t, floor + 60).await.unwrap();
    assert_eq!(db.read_mark("phone", t).await.unwrap(), floor + 60);
    assert_eq!(
        db.read_mark("laptop", t).await.unwrap(),
        0,
        "a device nobody knows has read nothing"
    );
}

#[tokio::test]
async fn a_new_device_starts_with_everything_before_it_read() {
    let db = Db::open(&temp_dir("tlist-floor")).unwrap();
    let a = bot(&db, "甲").await;
    let t = db.thread_for_bot(a).await.unwrap().unwrap().id;
    text(&db, t, "text.done", "before login").await;
    device(&db, "late").await;
    assert!(with_unread(&db, "late").await.is_empty());
    let floor = db.read_mark("late", t).await.unwrap();
    assert_eq!(floor, db.tail_seq().await.unwrap());
    db.mark_read("late", t, 1).await.unwrap();
    assert_eq!(
        db.read_mark("late", t).await.unwrap(),
        floor,
        "a mark below the floor changes nothing"
    );
}

#[tokio::test]
async fn threads_list_newest_first_by_archive_state_with_paging() {
    let db = Db::open(&temp_dir("tlist-list")).unwrap();
    let a = bot(&db, "甲").await;
    let other = bot(&db, "乙").await;
    let mut ids = Vec::new();
    for _ in 0..4 {
        ids.push(db.create_thread(a).await.unwrap().unwrap().id);
    }
    let foreign = db.create_thread(other).await.unwrap().unwrap().id;
    let raw = rusqlite::Connection::open(db.path()).unwrap();
    for (i, id) in ids.iter().enumerate() {
        raw.execute(
            "UPDATE threads SET updated_ms = ?2 WHERE id = ?1",
            [*id, 1000 + i as i64],
        )
        .unwrap();
    }
    raw.execute(
        "UPDATE threads SET updated_ms = 5000 WHERE id = ?1",
        [foreign],
    )
    .unwrap();
    let page = |before, limit| {
        let db = db.clone();
        async move { db.list_threads(a, false, before, limit, "d").await.unwrap() }
    };
    let first = page(None, 2).await;
    assert_eq!(
        first.iter().map(|r| r.thread.id).collect::<Vec<_>>(),
        [ids[3], ids[2]]
    );
    let last = &first[1].thread;
    let second = page(Some((last.updated_ms, last.id)), 2).await;
    assert_eq!(
        second.iter().map(|r| r.thread.id).collect::<Vec<_>>(),
        [ids[1], ids[0]]
    );
    assert!(
        page(Some((1000, ids[0])), 5).await.is_empty(),
        "nothing older than the oldest"
    );
    db.set_archived(ids[3], true).await.unwrap();
    let archived = db.list_threads(a, true, None, 10, "d").await.unwrap();
    assert_eq!(
        archived.iter().map(|r| r.thread.id).collect::<Vec<_>>(),
        [ids[3]]
    );
    assert_eq!(page(None, 10).await.len(), 3);
    db.delete_thread(ids[2]).await.unwrap();
    assert_eq!(page(None, 10).await.len(), 2);
}

#[tokio::test]
async fn each_listed_thread_says_whether_the_device_has_unread_replies() {
    let db = Db::open(&temp_dir("tlist-list-unread")).unwrap();
    let a = bot(&db, "甲").await;
    let t1 = db.create_thread(a).await.unwrap().unwrap().id;
    let t2 = db.create_thread(a).await.unwrap().unwrap().id;
    device(&db, "phone").await;
    let r1 = text(&db, t1, "text.done", "reply 1").await;
    text(&db, t2, "text.done", "reply 2").await;
    let unread = |rows: Vec<crate::ThreadRow>| -> Vec<(i64, bool)> {
        let mut v: Vec<_> = rows.into_iter().map(|r| (r.thread.id, r.unread)).collect();
        v.sort_unstable();
        v
    };
    let rows = db.list_threads(a, false, None, 10, "phone").await.unwrap();
    assert_eq!(unread(rows), [(t1, true), (t2, true)]);
    db.mark_read("phone", t1, r1).await.unwrap();
    let rows = db.list_threads(a, false, None, 10, "phone").await.unwrap();
    assert_eq!(unread(rows), [(t1, false), (t2, true)]);
}

#[tokio::test]
async fn bot_thread_ids_include_archived_but_not_deleted_threads() {
    let db = Db::open(&temp_dir("tlist-ids")).unwrap();
    let a = bot(&db, "甲").await;
    let other = bot(&db, "乙").await;
    let t1 = db.create_thread(a).await.unwrap().unwrap().id;
    let t2 = db.create_thread(a).await.unwrap().unwrap().id;
    let t3 = db.create_thread(a).await.unwrap().unwrap().id;
    db.create_thread(other).await.unwrap();
    db.set_archived(t2, true).await.unwrap();
    db.delete_thread(t3).await.unwrap();
    assert_eq!(db.bot_thread_ids(a).await.unwrap(), [t1, t2]);
    assert!(db.bot_thread_ids(999).await.unwrap().is_empty());
}

// FR-sch-5
#[tokio::test]
async fn threads_of_scheduled_workflows_can_be_kept_apart() {
    let db = Db::open(&temp_dir("threads-scheduled")).unwrap();
    let b = bot(&db, "研究助理").await;
    let plain = db.create_thread(b).await.unwrap().unwrap().id;
    let timed = db.create_thread(b).await.unwrap().unwrap().id;
    let run = db
        .append(NewEvent::new(
            "flow.run",
            "flow",
            serde_json::json!({ "flow_id": 9, "state": "running", "by": "schedule" }).to_string(),
        ))
        .await
        .unwrap();
    db.append(NewEvent::new(
        "flow.step",
        "flow",
        serde_json::json!({ "run_id": run, "node": 2, "state": "running", "thread_id": timed })
            .to_string(),
    ))
    .await
    .unwrap();
    db.set_job("flow", 9, "{}", 0, Some(1)).await.unwrap();
    let ids = |rows: Vec<crate::ThreadRow>| rows.iter().map(|r| r.thread.id).collect::<Vec<_>>();
    let only = db
        .list_threads_in(b, false, Some(true), None, 50, "d")
        .await
        .unwrap();
    assert_eq!(ids(only), vec![timed]);
    let rest = db
        .list_threads_in(b, false, Some(false), None, 50, "d")
        .await
        .unwrap();
    assert_eq!(ids(rest), vec![plain]);
    let all = db.list_threads(b, false, None, 50, "d").await.unwrap();
    assert_eq!(all.len(), 2);
}

#[tokio::test]
async fn a_replys_line_is_its_answer_not_what_it_said_on_the_way() {
    let db = Db::open(&temp_dir("tlist-final")).unwrap();
    let a = bot(&db, "甲").await;
    let t = db.thread_for_bot(a).await.unwrap().unwrap().id;
    let body = serde_json::json!({ "text": "我先看一下。\n寫好了。", "final": "寫好了。" });
    say(&db, t, "text.done", &body.to_string()).await;
    assert_eq!(db.bot_activity().await.unwrap()[0].line, "寫好了。");
    // the rules changed the text: all of it is what it shows
    let body = serde_json::json!({ "text": "改過的", "final": "原來的", "original": "原來" });
    say(&db, t, "text.done", &body.to_string()).await;
    assert_eq!(db.bot_activity().await.unwrap()[0].line, "改過的");
}
