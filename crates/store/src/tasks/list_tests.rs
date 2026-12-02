//! Tests of listing tasks: every filter, paging by rank and id, counts, and one task by id.

use serde_json::{Value, json};

use crate::test_support::temp_dir;
use crate::{Db, NewEvent, TaskFilter};

async fn ev(db: &Db, bot: i64, thread: i64, kind: &str, body: Value) -> u64 {
    let mut e = NewEvent::new(kind, "bot", body.to_string());
    e.bot_id = Some(bot);
    e.thread_id = Some(thread);
    e.turn_id = Some(1);
    db.append(e).await.unwrap()
}

async fn start(db: &Db, bot: i64, thread: i64, text: &str) -> i64 {
    let id = ev(db, bot, thread, "chat.user", json!({ "text": text })).await;
    ev(db, bot, thread, "turn.started", json!({})).await;
    i64::try_from(id).unwrap()
}

async fn end(db: &Db, bot: i64, thread: i64, reason: &str) {
    let body = json!({ "reason": reason, "provider_id": 1, "model": "m", "usage": {} });
    ev(db, bot, thread, "turn.ended", body).await;
}

fn ids(rows: &[crate::TaskRow]) -> Vec<i64> {
    rows.iter().map(|r| r.id).collect()
}

#[tokio::test]
async fn the_bot_and_status_filters_pick_matching_tasks_only() {
    let db = Db::open(&temp_dir("tlist2-bot")).unwrap();
    let a = start(&db, 1, 10, "a").await;
    end(&db, 1, 10, "done").await;
    let b = start(&db, 2, 11, "b").await;
    let c = start(&db, 1, 12, "c").await;
    end(&db, 1, 12, "failed").await;
    let f = |bot, status: Option<&str>| TaskFilter {
        bot_id: bot,
        status: status.map(str::to_owned),
        ..TaskFilter::default()
    };
    assert_eq!(
        ids(&db.list_tasks(f(Some(1), None), 10).await.unwrap()),
        [c, a]
    );
    assert_eq!(
        ids(&db.list_tasks(f(None, Some("running")), 10).await.unwrap()),
        [b]
    );
    assert_eq!(
        ids(&db.list_tasks(f(Some(1), Some("failed")), 10).await.unwrap()),
        [c]
    );
    assert!(
        db.list_tasks(f(Some(2), Some("done")), 10)
            .await
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn the_time_window_includes_its_start_and_excludes_its_end() {
    let db = Db::open(&temp_dir("tlist2-time")).unwrap();
    let a = start(&db, 1, 10, "a").await;
    let b = start(&db, 1, 11, "b").await;
    let raw = rusqlite::Connection::open(db.path()).unwrap();
    raw.execute("UPDATE tasks SET started_ms = 1000 WHERE id = ?1", [a])
        .unwrap();
    raw.execute("UPDATE tasks SET started_ms = 2000 WHERE id = ?1", [b])
        .unwrap();
    let win = |from, to| TaskFilter {
        from_ms: from,
        to_ms: to,
        ..TaskFilter::default()
    };
    assert_eq!(
        ids(&db
            .list_tasks(win(Some(1000), Some(2000)), 10)
            .await
            .unwrap()),
        [a]
    );
    assert_eq!(
        ids(&db.list_tasks(win(Some(1001), None), 10).await.unwrap()),
        [b]
    );
    assert_eq!(
        ids(&db.list_tasks(win(None, Some(2001)), 10).await.unwrap()),
        [b, a]
    );
}

#[tokio::test]
async fn the_text_search_reads_wildcards_literally_and_an_empty_one_is_no_filter() {
    let db = Db::open(&temp_dir("tlist2-query")).unwrap();
    let a = start(&db, 1, 10, "save 100% of it").await;
    let b = start(&db, 1, 11, "save 1000 of it").await;
    let q = |t: &str| TaskFilter {
        query: Some(t.into()),
        ..TaskFilter::default()
    };
    assert_eq!(ids(&db.list_tasks(q(""), 10).await.unwrap()), [b, a]);
    assert_eq!(ids(&db.list_tasks(q("0%"), 10).await.unwrap()), [a]);
    assert_eq!(
        ids(&db.list_tasks(q("1_0"), 10).await.unwrap()),
        Vec::<i64>::new()
    );
}

#[tokio::test]
async fn paging_continues_after_the_rank_and_id_of_the_last_row() {
    let db = Db::open(&temp_dir("tlist2-page")).unwrap();
    let mut all = Vec::new();
    for i in 0..5 {
        all.push(start(&db, 1, 10 + i, "t").await);
        end(&db, 1, 10 + i, "done").await;
    }
    let waiting = start(&db, 1, 30, "w").await;
    ev(&db, 1, 30, "gate.asked", json!({})).await;
    let first = db.list_tasks(TaskFilter::default(), 3).await.unwrap();
    assert_eq!(ids(&first), [waiting, all[4], all[3]]);
    let last = first.last().unwrap();
    let f = TaskFilter {
        after: Some((last.rank, last.id)),
        ..TaskFilter::default()
    };
    let rest = db.list_tasks(f, 10).await.unwrap();
    assert_eq!(ids(&rest), [all[2], all[1], all[0]]);
    let f = TaskFilter {
        after: Some((1, i64::MAX)),
        ..TaskFilter::default()
    };
    assert_eq!(
        ids(&db.list_tasks(f, 2).await.unwrap()),
        [all[4], all[3]],
        "past the waiting rank"
    );
}

#[tokio::test]
async fn searching_finds_text_in_the_tasks_own_events_only() {
    let db = Db::open(&temp_dir("tlist2-events")).unwrap();
    let first = start(&db, 1, 10, "first").await;
    let call = json!({ "id": "a", "name": "shell", "kind": "run", "args": { "command": "cat zebra.txt" } });
    ev(&db, 1, 10, "tool.call", call).await;
    ev(&db, 1, 10, "text.delta", json!({ "text": "giraffe" })).await;
    end(&db, 1, 10, "done").await;
    let second = start(&db, 1, 10, "second").await;
    let q = |t: &str| TaskFilter {
        query: Some(t.into()),
        ..TaskFilter::default()
    };
    assert_eq!(ids(&db.list_tasks(q("zebra"), 10).await.unwrap()), [first]);
    assert!(
        db.list_tasks(q("giraffe"), 10).await.unwrap().is_empty(),
        "text deltas are left out"
    );
    assert_eq!(
        ids(&db.list_tasks(q("second"), 10).await.unwrap()),
        [second]
    );
}

// FR-act-12
#[tokio::test]
async fn counts_tell_waiting_from_running_and_ignore_finished_tasks() {
    let db = Db::open(&temp_dir("tlist2-counts")).unwrap();
    assert_eq!(db.task_counts().await.unwrap(), (0, 0));
    start(&db, 1, 10, "run").await;
    start(&db, 1, 11, "wait").await;
    ev(&db, 1, 11, "loop.paused", json!({})).await;
    start(&db, 1, 12, "over").await;
    end(&db, 1, 12, "stopped").await;
    assert_eq!(db.task_counts().await.unwrap(), (1, 1));
}

#[tokio::test]
async fn one_task_by_id_has_its_price_status_and_model() {
    let db = Db::open(&temp_dir("tlist2-get")).unwrap();
    assert!(db.get_task(5).await.unwrap().is_none());
    let t = start(&db, 3, 10, "x".repeat(400).as_str()).await;
    let call = json!({ "provider_id": 1, "model": "m", "input": 2_000_000, "output": 1_000_000 });
    ev(&db, 3, 10, "model.call", call).await;
    end(&db, 3, 10, "done").await;
    let row = db.get_task(t).await.unwrap().unwrap();
    assert_eq!(
        (row.bot_id, row.thread_id, row.status.as_str()),
        (3, 10, "done")
    );
    assert_eq!(row.text.chars().count(), 300, "the text is cut");
    assert_eq!(row.model.as_deref(), Some("m"));
    assert_eq!(row.cost, None, "no price, no cost");
    assert!(row.ended_ms.is_some() && !row.stuck);
    db.set_provider_price(1, Some(1.0), Some(2.0))
        .await
        .unwrap();
    let priced = db.get_task(t).await.unwrap().unwrap();
    assert!((priced.cost.unwrap() - 4.0).abs() < 1e-9);
}
