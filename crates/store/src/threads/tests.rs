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
        group_id: None,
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

fn said(thread: i64, kind: &str, text: &str) -> NewEvent {
    let mut e = NewEvent::new(
        kind,
        "user",
        serde_json::json!({ "text": text }).to_string(),
    );
    e.thread_id = Some(thread);
    e
}

// FR-thr-14, NFR-thr-4
#[tokio::test]
async fn deleted_thread_keeps_events() {
    let db = Db::open(&temp_dir("thread-delete")).unwrap();
    let b = bot(&db, "甲").await;
    let t = db.thread_for_bot(b).await.unwrap().unwrap().id;
    db.append(said(t, "chat.user", "獨特的蘋果派食譜"))
        .await
        .unwrap();
    assert_eq!(
        db.search_messages("蘋果派", None, 10).await.unwrap().len(),
        1
    );
    assert!(db.delete_thread(t).await.unwrap());
    assert!(!db.delete_thread(9999).await.unwrap());
    // gone from lists and search, but the events and the row are still there
    assert!(
        db.list_threads(b, false, None, 10, "d")
            .await
            .unwrap()
            .is_empty()
    );
    assert!(
        db.search_messages("蘋果派", None, 10)
            .await
            .unwrap()
            .is_empty()
    );
    let kept = db.thread_history(t).await.unwrap();
    assert!(kept.iter().any(|e| e.data.kind == "chat.user"));
    assert!(
        db.get_thread(t)
            .await
            .unwrap()
            .unwrap()
            .deleted_ms
            .is_some()
    );
    // a deleted thread is not "the Bot's thread" any more
    let fresh = db.thread_for_bot(b).await.unwrap().unwrap();
    assert_ne!(fresh.id, t);
}

// FR-thr-13
#[tokio::test]
async fn search_finds_chinese_two_chars() {
    let db = Db::open(&temp_dir("thread-search")).unwrap();
    let b = bot(&db, "甲").await;
    let other = bot(&db, "乙").await;
    let t = db.thread_for_bot(b).await.unwrap().unwrap().id;
    let u = db.thread_for_bot(other).await.unwrap().unwrap().id;
    let s1 = db
        .append(said(t, "chat.user", "今天想吃拉麵還是蘋果派？"))
        .await
        .unwrap();
    db.append(said(t, "text.done", "我建議吃 Ramen。"))
        .await
        .unwrap();
    db.append(said(u, "chat.user", "拉麵的湯頭怎麼熬"))
        .await
        .unwrap();
    db.append(said(t, "text.delta", "拉麵")).await.unwrap();
    // two characters: LIKE fallback; deltas are not indexed
    let hits = db.search_messages("拉麵", None, 10).await.unwrap();
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[1].seq, s1);
    assert!(hits[1].snippet.contains("拉麵"));
    assert_eq!(
        db.search_messages("拉麵", Some(other), 10)
            .await
            .unwrap()
            .len(),
        1
    );
    // one character
    assert_eq!(db.search_messages("湯", None, 10).await.unwrap().len(), 1);
    // three or more characters use the index; case does not matter
    assert_eq!(
        db.search_messages("蘋果派", None, 10).await.unwrap().len(),
        1
    );
    assert_eq!(
        db.search_messages("ramen", None, 10).await.unwrap().len(),
        1
    );
    assert!(db.search_messages("  ", None, 10).await.unwrap().is_empty());
    assert!(db.search_messages("%", None, 10).await.unwrap().is_empty());
    // archived threads can still be found
    db.set_archived(t, true).await.unwrap();
    assert_eq!(
        db.search_messages("蘋果派", None, 10).await.unwrap().len(),
        1
    );
}

// FR-thr-6
#[tokio::test]
async fn unread_per_device() {
    let db = Db::open(&temp_dir("thread-unread")).unwrap();
    let b = bot(&db, "甲").await;
    let t = db.thread_for_bot(b).await.unwrap().unwrap().id;
    db.append(said(t, "chat.user", "嗨")).await.unwrap();
    let unread = |d: &'static str| {
        let db = db.clone();
        async move { db.list_threads(b, false, None, 10, d).await.unwrap()[0].unread }
    };
    assert!(!unread("a").await, "your own message is not unread");
    let reply = db.append(said(t, "text.done", "你好")).await.unwrap();
    assert!(unread("a").await);
    assert!(unread("b").await);
    assert_eq!(
        db.bot_states("a").await.unwrap()[0].need,
        crate::ThreadNeed::Unread
    );
    db.mark_read("a", t, reply).await.unwrap();
    assert!(!unread("a").await);
    assert!(unread("b").await);
    assert_eq!(
        db.bot_states("a").await.unwrap()[0].need,
        crate::ThreadNeed::Running
    );
    assert_eq!(
        db.bot_states("b").await.unwrap()[0].need,
        crate::ThreadNeed::Unread
    );
    // an older mark never moves the position back
    db.mark_read("a", t, 1).await.unwrap();
    assert!(!unread("a").await);
    db.append(said(t, "text.done", "還有")).await.unwrap();
    assert!(unread("a").await);
}

// FR-thr-1
#[tokio::test]
async fn titles_archive_and_paging() {
    let db = Db::open(&temp_dir("thread-manage")).unwrap();
    let b = bot(&db, "甲").await;
    let first = db.thread_for_bot(b).await.unwrap().unwrap();
    let second = db.create_thread(b).await.unwrap().unwrap();
    assert!(db.create_thread(999).await.unwrap().is_none());
    assert_eq!(db.thread_for_bot(b).await.unwrap().unwrap().id, second.id);
    let t = db.set_auto_title(first.id, "自動").await.unwrap().unwrap();
    assert_eq!(t.title(), "自動");
    let t = db
        .rename_thread(first.id, "  我取的 ")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(t.title(), "我取的");
    assert!(db.rename_thread(first.id, &"長".repeat(41)).await.is_err());
    assert!(db.rename_thread(first.id, "兩\n行").await.is_err());
    let t = db.rename_thread(first.id, "").await.unwrap().unwrap();
    assert_eq!(
        t.title(),
        "自動",
        "clearing falls back to the automatic title"
    );
    let kinds: Vec<String> = db
        .thread_history(first.id)
        .await
        .unwrap()
        .into_iter()
        .map(|e| e.data.kind)
        .collect();
    assert_eq!(kinds, ["thread.titled", "thread.renamed", "thread.renamed"]);
    db.set_archived(first.id, true).await.unwrap();
    let live = db.list_threads(b, false, None, 10, "d").await.unwrap();
    assert_eq!(live.len(), 1);
    let old = db.list_threads(b, true, None, 10, "d").await.unwrap();
    assert_eq!(old[0].thread.id, first.id);
    db.set_archived(first.id, false).await.unwrap();
    let page = db.list_threads(b, false, None, 1, "d").await.unwrap();
    let last = &page[0].thread;
    let rest = db
        .list_threads(b, false, Some((last.updated_ms, last.id)), 10, "d")
        .await
        .unwrap();
    assert_eq!(page.len() + rest.len(), 2);
    assert_ne!(rest[0].thread.id, last.id);
}

#[tokio::test]
#[ignore = "perf: run with `make perf`"]
async fn search_in_100k_messages() {
    let db = Db::open(&temp_dir("thread-search-perf")).unwrap();
    let b = bot(&db, "甲").await;
    let mut ids = Vec::new();
    for _ in 0..1000 {
        ids.push(db.create_thread(b).await.unwrap().unwrap().id);
    }
    let words = [
        "蘋果", "拉麵", "天氣", "程式", "旅行", "咖啡", "音樂", "電影", "運動", "閱讀",
    ];
    db.write(move |conn| {
        let tx = conn.transaction()?;
        for n in 0..100_000usize {
            let text = format!(
                "第{n}則：{}{}{}，今天聊到{}和{}的事情",
                words[n % 10],
                words[(n / 10) % 10],
                words[(n / 100) % 10],
                words[(n / 7) % 10],
                words[(n / 13) % 10]
            );
            let kind = if n % 2 == 0 { "chat.user" } else { "text.done" };
            crate::events::insert_in(&tx, &said(ids[n % 1000], kind, &text))?;
        }
        tx.commit()?;
        Ok(())
    })
    .await
    .unwrap();
    for q in ["第99999則", "蘋果拉麵", "拉麵"] {
        let start = std::time::Instant::now();
        let hits = db.search_messages(q, None, 50).await.unwrap();
        let took = start.elapsed();
        println!(
            "search {q:?}: {} hits in {took:?} (100k messages, 1000 threads)",
            hits.len()
        );
        assert!(!hits.is_empty());
        assert!(took < std::time::Duration::from_secs(1), "{q}: {took:?}");
    }
}

#[tokio::test]
async fn migration_indexes_existing_messages() {
    let dir = temp_dir("thread-backfill");
    let old = Db::open_with(&dir, &crate::MIGRATIONS[..9]).unwrap();
    let path = old.path().to_path_buf();
    drop(old);
    let conn = rusqlite::Connection::open(&path).unwrap();
    for (kind, body) in [
        ("chat.user", r#"{"text":"很久以前的問題"}"#),
        ("text.done", r#"{"text":"很久以前的答案"}"#),
        ("text.done", "not json"),
        ("chat.user", "{}"),
    ] {
        conn.execute(
            "INSERT INTO events (at_ms, thread_id, kind, actor, body, v) VALUES (0, 1, ?1, 'user', ?2, 1)",
            [kind, body],
        )
        .unwrap();
    }
    conn.execute(
        "INSERT INTO bots (id, name, description, instructions, face_json, pinned, sort, created_ms)
         VALUES (1, 'x', '', '', '{}', 1, 0, 0)",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO threads (id, bot_id, created_ms, updated_ms) VALUES (1, 1, 0, 0)",
        [],
    )
    .unwrap();
    drop(conn);
    let db = Db::open(&dir).unwrap();
    assert_eq!(
        db.search_messages("很久以前", None, 10)
            .await
            .unwrap()
            .len(),
        2
    );
}

#[tokio::test]
async fn thread_changes_are_broadcast() {
    let db = Db::open(&temp_dir("thread-notify")).unwrap();
    let b = bot(&db, "甲").await;
    let t = db.thread_for_bot(b).await.unwrap().unwrap().id;
    let mut rx = db.subscribe();
    db.set_auto_title(t, "標題").await.unwrap();
    assert!(rx.try_recv().is_ok());
    db.rename_thread(t, "改名").await.unwrap();
    assert!(rx.try_recv().is_ok());
}

#[tokio::test]
async fn search_finds_thread_names() {
    let db = Db::open(&temp_dir("thread-search-names")).unwrap();
    let b = bot(&db, "甲").await;
    let other = bot(&db, "乙").await;
    let t = db.thread_for_bot(b).await.unwrap().unwrap().id;
    let u = db.thread_for_bot(other).await.unwrap().unwrap().id;
    db.set_auto_title(t, "網站改版的事").await.unwrap();
    db.rename_thread(u, "改版 Q3 報價").await.unwrap();
    // either kind of name, ignoring case; the custom name is the one shown
    let hits = db.search_titles("改版", None, 10).await.unwrap();
    assert_eq!(hits.len(), 2);
    assert!(hits.iter().any(|h| h.thread_title == "改版 Q3 報價"));
    assert_eq!(db.search_titles("q3", None, 10).await.unwrap().len(), 1);
    // one Bot only
    let own = db.search_titles("改版", Some(b), 10).await.unwrap();
    assert_eq!((own.len(), own[0].thread_id), (1, t));
    // wildcards are plain characters; empty finds nothing
    assert!(db.search_titles("%", None, 10).await.unwrap().is_empty());
    assert!(db.search_titles(" ", None, 10).await.unwrap().is_empty());
}
