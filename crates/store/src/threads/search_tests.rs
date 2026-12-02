//! Tests of searching messages and thread names, and of the snippet shown for a hit.

use super::{like_pattern, snippet};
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

async fn say(db: &Db, thread: i64, kind: &str, text: &str) -> u64 {
    let mut e = NewEvent::new(
        kind,
        "user",
        serde_json::json!({ "text": text }).to_string(),
    );
    e.thread_id = Some(thread);
    db.append(e).await.unwrap()
}

#[test]
fn like_pattern_wraps_and_escapes_wildcards() {
    assert_eq!(like_pattern("abc"), "%abc%");
    assert_eq!(like_pattern("50%_\\"), "%50\\%\\_\\\\%");
    assert_eq!(like_pattern(""), "%%");
}

#[test]
fn snippet_keeps_context_and_marks_what_was_cut() {
    let text = format!("{}needle{}", "a".repeat(40), "b".repeat(60));
    let s = snippet(&text, "needle");
    assert!(s.starts_with('…') && s.ends_with('…'), "{s}");
    assert!(s.contains("needle"));
    let inner: Vec<char> = s.trim_matches('…').chars().collect();
    assert_eq!(inner.len(), 15 + 6 + 25);
}

#[test]
fn snippet_of_a_short_text_is_the_text_itself() {
    assert_eq!(
        snippet("hello world", "WORLD"),
        "hello world",
        "case is ignored"
    );
    assert_eq!(snippet("line one\nline two", "two"), "line one line two");
}

#[test]
fn snippet_without_a_match_or_needle_starts_at_the_beginning() {
    let text = "x".repeat(100);
    let s = snippet(&text, "zzz");
    assert!(!s.starts_with('…') && s.ends_with('…'));
    assert!(snippet("abc", "").starts_with("abc"));
    assert_eq!(snippet("", "q"), "");
}

#[tokio::test]
async fn blank_queries_find_nothing() {
    let db = Db::open(&temp_dir("search-blank")).unwrap();
    let b = bot(&db, "甲").await;
    let t = db.thread_for_bot(b).await.unwrap().unwrap().id;
    say(&db, t, "chat.user", "hello there").await;
    assert!(
        db.search_messages("   ", None, 10)
            .await
            .unwrap()
            .is_empty()
    );
    assert!(db.search_titles("", None, 10).await.unwrap().is_empty());
}

#[tokio::test]
async fn short_and_long_queries_both_find_messages_newest_first() {
    let db = Db::open(&temp_dir("search-kinds")).unwrap();
    let b = bot(&db, "甲").await;
    let t = db.thread_for_bot(b).await.unwrap().unwrap().id;
    let first = say(&db, t, "chat.user", "ab first message").await;
    let second = say(&db, t, "text.done", "an AB reply with Banana").await;
    say(&db, t, "text.delta", "ab never indexed").await;
    let short = db.search_messages("ab", None, 10).await.unwrap();
    assert_eq!(
        short.iter().map(|h| h.seq).collect::<Vec<_>>(),
        [second, first]
    );
    let long = db.search_messages("banana", None, 10).await.unwrap();
    assert_eq!(long.len(), 1);
    assert_eq!((long[0].bot_id, long[0].thread_id), (b, t));
    assert!(long[0].snippet.contains("Banana"));
    let cut = db.search_messages("ab", None, 1).await.unwrap();
    assert_eq!(cut.len(), 1);
    assert_eq!(cut[0].seq, second, "the limit keeps the newest");
}

#[tokio::test]
async fn quotes_and_wildcards_in_the_query_are_taken_literally() {
    let db = Db::open(&temp_dir("search-literal")).unwrap();
    let b = bot(&db, "甲").await;
    let t = db.thread_for_bot(b).await.unwrap().unwrap().id;
    say(&db, t, "chat.user", r#"she said "hello world" loudly"#).await;
    say(&db, t, "chat.user", "100% sure").await;
    say(&db, t, "chat.user", "1000 sure").await;
    assert_eq!(
        db.search_messages(r#""hello"#, None, 10)
            .await
            .unwrap()
            .len(),
        1
    );
    assert_eq!(db.search_messages("0%", None, 10).await.unwrap().len(), 1);
    assert_eq!(db.search_messages("%", None, 10).await.unwrap().len(), 1);
}

#[tokio::test]
async fn search_covers_archived_threads_but_not_deleted_ones_and_can_pick_a_bot() {
    let db = Db::open(&temp_dir("search-scope")).unwrap();
    let (a, b) = (bot(&db, "甲").await, bot(&db, "乙").await);
    let ta = db.thread_for_bot(a).await.unwrap().unwrap().id;
    let tb = db.thread_for_bot(b).await.unwrap().unwrap().id;
    let old = db.create_thread(a).await.unwrap().unwrap().id;
    say(&db, ta, "chat.user", "shared keyword here").await;
    say(&db, tb, "chat.user", "shared keyword there").await;
    say(&db, old, "chat.user", "shared keyword archived").await;
    db.set_archived(old, true).await.unwrap();
    assert_eq!(
        db.search_messages("keyword", None, 10).await.unwrap().len(),
        3
    );
    let only_a = db.search_messages("keyword", Some(a), 10).await.unwrap();
    assert_eq!(only_a.len(), 2);
    assert!(only_a.iter().all(|h| h.bot_id == a));
    db.delete_thread(old).await.unwrap();
    assert_eq!(
        db.search_messages("keyword", Some(a), 10)
            .await
            .unwrap()
            .len(),
        1
    );
}

#[tokio::test]
async fn a_hit_is_titled_by_the_custom_title_before_the_automatic_one() {
    let db = Db::open(&temp_dir("search-hit-title")).unwrap();
    let b = bot(&db, "甲").await;
    let t = db.thread_for_bot(b).await.unwrap().unwrap().id;
    say(&db, t, "chat.user", "find this text").await;
    db.set_auto_title(t, "Auto name").await.unwrap();
    let hit = db.search_messages("this text", None, 5).await.unwrap();
    assert_eq!(hit[0].thread_title, "Auto name");
    db.rename_thread(t, "My name").await.unwrap();
    let hit = db.search_messages("this text", None, 5).await.unwrap();
    assert_eq!(hit[0].thread_title, "My name");
}

#[tokio::test]
async fn thread_names_match_ignoring_case_by_either_title() {
    let db = Db::open(&temp_dir("search-titles")).unwrap();
    let (a, b) = (bot(&db, "甲").await, bot(&db, "乙").await);
    let t1 = db.thread_for_bot(a).await.unwrap().unwrap().id;
    let t2 = db.create_thread(a).await.unwrap().unwrap().id;
    let t3 = db.thread_for_bot(b).await.unwrap().unwrap().id;
    db.set_auto_title(t1, "Trip to Rome").await.unwrap();
    db.rename_thread(t2, "rome budget").await.unwrap();
    db.set_auto_title(t3, "ROME again").await.unwrap();
    let raw = rusqlite::Connection::open(db.path()).unwrap();
    for (t, ms) in [(t1, 100), (t2, 300), (t3, 200)] {
        raw.execute("UPDATE threads SET updated_ms = ?2 WHERE id = ?1", [t, ms])
            .unwrap();
    }
    let all = db.search_titles("Rome", None, 10).await.unwrap();
    assert_eq!(
        all.iter().map(|h| h.thread_id).collect::<Vec<_>>(),
        [t2, t3, t1]
    );
    assert_eq!(all[0].thread_title, "rome budget");
    let mine = db.search_titles("rome", Some(b), 10).await.unwrap();
    assert_eq!(mine.len(), 1);
    assert_eq!(mine[0].bot_id, b);
    assert_eq!(db.search_titles("rome", None, 2).await.unwrap().len(), 2);
    db.delete_thread(t2).await.unwrap();
    assert_eq!(db.search_titles("rome", None, 10).await.unwrap().len(), 2);
    assert!(
        db.search_titles("100%", None, 10).await.unwrap().is_empty(),
        "% is not a wildcard"
    );
}
