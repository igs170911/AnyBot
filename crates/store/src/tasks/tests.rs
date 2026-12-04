//! Tasks worked out from events: order, filters, paging, counts, usage, rebuild.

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

/// A message and the start of its turn; returns the task id.
async fn start(db: &Db, bot: i64, thread: i64, text: &str) -> i64 {
    let id = ev(db, bot, thread, "chat.user", json!({ "text": text })).await;
    ev(db, bot, thread, "turn.started", json!({})).await;
    i64::try_from(id).unwrap()
}

async fn end(db: &Db, bot: i64, thread: i64, reason: &str) {
    let body = json!({ "reason": reason, "provider_id": 1, "model": "m", "usage": {} });
    ev(db, bot, thread, "turn.ended", body).await;
}

fn all() -> TaskFilter {
    TaskFilter::default()
}

// FR-thr-5, FR-act-8, FR-act-11
#[tokio::test]
async fn waiting_first_then_running_then_newest() {
    let db = Db::open(&temp_dir("tasks-order")).unwrap();
    let a = start(&db, 1, 10, "a").await;
    end(&db, 1, 10, "done").await;
    let b = start(&db, 1, 11, "b").await;
    let c = start(&db, 2, 12, "c").await;
    ev(&db, 2, 12, "gate.asked", json!({ "id": "x" })).await;
    let d = start(&db, 2, 13, "d").await;
    end(&db, 2, 13, "failed").await;
    let rows = db.list_tasks(all(), 50).await.unwrap();
    let ids: Vec<i64> = rows.iter().map(|r| r.id).collect();
    assert_eq!(ids, [c, b, d, a]);
    let status: Vec<&str> = rows.iter().map(|r| r.status.as_str()).collect();
    assert_eq!(status, ["waiting", "running", "failed", "done"]);
    assert_eq!(db.task_counts().await.unwrap(), (1, 1));
    // the yellow dot: only Bot 2 has a card open
    assert_eq!(db.bots_waiting().await.unwrap(), [2]);
    // 「等你」 in the thread list: only that thread of Bot 2 (FR-thr-5)
    assert_eq!(db.threads_waiting(2).await.unwrap(), [12]);
    assert!(db.threads_waiting(1).await.unwrap().is_empty());
    // the person answers: running again, then it ends
    ev(&db, 2, 12, "gate.answered", json!({ "id": "x" })).await;
    assert_eq!(db.get_task(c).await.unwrap().unwrap().status, "running");
    assert!(db.threads_waiting(2).await.unwrap().is_empty());
    end(&db, 2, 12, "stopped").await;
    assert_eq!(db.get_task(c).await.unwrap().unwrap().status, "stopped");
}

// FR-act-11
#[tokio::test]
async fn pages_have_no_cap_and_filters_apply() {
    let db = Db::open(&temp_dir("tasks-page")).unwrap();
    for i in 0..130 {
        let (bot, thread) = (1 + i % 2, 100 + i);
        start(&db, bot, thread, &format!("task {i}")).await;
        end(&db, bot, thread, if i % 5 == 0 { "failed" } else { "done" }).await;
    }
    let mut seen = Vec::new();
    let mut after = None;
    loop {
        let rows = db
            .list_tasks(TaskFilter { after, ..all() }, 50)
            .await
            .unwrap();
        if rows.is_empty() {
            break;
        }
        after = rows.last().map(|r| (r.rank, r.id));
        seen.extend(rows.iter().map(|r| r.id));
    }
    assert_eq!(seen.len(), 130);
    assert!(
        seen.windows(2).all(|w| w[0] > w[1]),
        "newest first, no repeats"
    );
    let bot1 = TaskFilter {
        bot_id: Some(1),
        ..all()
    };
    assert_eq!(db.list_tasks(bot1, 500).await.unwrap().len(), 65);
    let failed = TaskFilter {
        status: Some("failed".into()),
        ..all()
    };
    assert_eq!(db.list_tasks(failed, 500).await.unwrap().len(), 26);
    let q = TaskFilter {
        query: Some("task 12".into()),
        ..all()
    };
    assert_eq!(db.list_tasks(q, 500).await.unwrap().len(), 11);
    let future = TaskFilter {
        from_ms: Some(i64::MAX / 2),
        ..all()
    };
    assert!(db.list_tasks(future, 500).await.unwrap().is_empty());
}

// FR-act-9
#[tokio::test]
async fn a_task_counts_what_it_did_and_costs_by_the_price() {
    let db = Db::open(&temp_dir("tasks-detail")).unwrap();
    let t = start(&db, 1, 10, "do it").await;
    for (id, name, kind, args) in [
        ("1", "read_file", "read", json!({ "path": "a.txt" })),
        ("2", "edit_file", "write", json!({ "path": "a.txt" })),
        ("3", "shell", "run", json!({ "command": "ls" })),
    ] {
        let body = json!({ "id": id, "name": name, "kind": kind, "args": args });
        ev(&db, 1, 10, "tool.call", body).await;
        let outcome = if id == "3" { "failed" } else { "done" };
        let body = json!({ "id": id, "outcome": outcome, "text": "ok", "duration_ms": 5 });
        ev(&db, 1, 10, "tool.finished", body).await;
    }
    let call = json!({ "provider_id": 1, "model": "m", "input": 1000, "output": 500 });
    ev(&db, 1, 10, "model.call", call).await;
    end(&db, 1, 10, "done").await;
    db.set_provider_price(1, Some(3.0), Some(15.0))
        .await
        .unwrap();
    let d = db.task_detail(t).await.unwrap().unwrap();
    let k = (
        d.task.reads,
        d.task.writes,
        d.task.runs,
        d.task.failed,
        d.task.steps,
    );
    assert_eq!(k, (1, 1, 1, 1, 3));
    assert_eq!((d.task.input, d.task.output), (1000, 500));
    assert!((d.task.cost.unwrap() - 0.0105).abs() < 1e-9);
    let steps: Vec<(&str, &str, &str)> = d
        .steps
        .iter()
        .map(|s| (s.name.as_str(), s.target.as_str(), s.outcome.as_str()))
        .collect();
    assert_eq!(
        steps,
        [
            ("read_file", "a.txt", "done"),
            ("edit_file", "a.txt", "done"),
            ("shell", "ls", "failed")
        ]
    );
}

// FR-act-7, FR-act-8
#[tokio::test]
async fn interrupted_and_interjections() {
    let db = Db::open(&temp_dir("tasks-interrupt")).unwrap();
    let t = start(&db, 1, 10, "go").await;
    // an interjection is not a task of its own
    ev(
        &db,
        1,
        10,
        "chat.user",
        json!({ "text": "more", "from_queue": 5 }),
    )
    .await;
    let body = json!({ "reason": "failed", "error_kind": "interrupted", "usage": {} });
    ev(&db, 1, 10, "turn.ended", body).await;
    let rows = db.list_tasks(all(), 10).await.unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!((rows[0].id, rows[0].status.as_str()), (t, "interrupted"));
}

// FR-act-16
#[tokio::test]
async fn usage_is_per_bot_per_day_in_the_viewers_time_zone() {
    let db = Db::open(&temp_dir("tasks-usage")).unwrap();
    start(&db, 1, 10, "x").await;
    for bot in [1, 2] {
        let call = json!({ "provider_id": 1, "model": "m", "input": 100, "output": 10 });
        ev(&db, bot, 10, "model.call", call).await;
    }
    let body = json!({ "id": "1", "name": "computer", "kind": "run", "args": { "action": "click", "x": 3, "y": 4 } });
    ev(&db, 1, 10, "tool.call", body).await;
    db.set_provider_price(1, Some(10.0), Some(20.0))
        .await
        .unwrap();
    let r = db.usage_report(0, i64::MAX / 2, 0).await.unwrap();
    assert_eq!(r.days.len(), 2);
    let one = r.days.iter().find(|d| d.bot_id == 1).unwrap();
    assert_eq!((one.input, one.output, one.calls), (100, 10, 1));
    assert!((one.cost - 0.0012).abs() < 1e-9);
    assert!(!one.unpriced);
    let clicks = r.tools.iter().find(|t| t.tool == "click").unwrap();
    assert_eq!((clicks.bot_id, clicks.n), (1, 1));
    assert!(r.tools.iter().any(|t| t.tool == "computer"));
}

// NFR-act-5
#[tokio::test]
async fn rebuilding_from_events_gives_the_same_answer() {
    let db = Db::open(&temp_dir("tasks-rebuild")).unwrap();
    for i in 0..5 {
        start(&db, 1, 10 + i, "t").await;
        let call = json!({ "provider_id": 1, "model": "m", "input": 7, "output": 3 });
        ev(&db, 1, 10 + i, "model.call", call).await;
        let body = json!({ "id": "1", "name": "read_file", "kind": "read", "args": {} });
        ev(&db, 1, 10 + i, "tool.call", body).await;
        end(&db, 1, 10 + i, "done").await;
    }
    let before = db.list_tasks(all(), 50).await.unwrap();
    let usage = db.usage_report(0, i64::MAX / 2, 0).await.unwrap();
    db.rebuild_derived().await.unwrap();
    assert_eq!(db.list_tasks(all(), 50).await.unwrap(), before);
    assert_eq!(db.usage_report(0, i64::MAX / 2, 0).await.unwrap(), usage);
}

// FR-act-10
#[tokio::test]
async fn a_running_task_with_no_news_for_a_long_time_is_marked_stuck() {
    let db = Db::open(&temp_dir("tasks-stuck")).unwrap();
    let t = start(&db, 1, 10, "slow").await;
    assert!(!db.get_task(t).await.unwrap().unwrap().stuck);
    // fifteen minutes and a bit with nothing new; the status itself stays
    let raw = rusqlite::Connection::open(db.path()).unwrap();
    raw.execute("UPDATE tasks SET last_ms = last_ms - 1000000", [])
        .unwrap();
    let task = db.get_task(t).await.unwrap().unwrap();
    assert!(task.stuck);
    assert_eq!(task.status, "running");
}

#[tokio::test]
async fn search_finds_words_in_any_event_of_the_task_only() {
    let db = Db::open(&temp_dir("tasks-search")).unwrap();
    start(&db, 1, 10, "first").await;
    let call =
        json!({ "id": "a", "name": "shell", "kind": "run", "args": { "command": "ls zebra" } });
    ev(&db, 1, 10, "tool.call", call).await;
    end(&db, 1, 10, "done").await;
    start(&db, 1, 10, "second").await;
    end(&db, 1, 10, "done").await;
    let find = |q: &str| {
        let f = TaskFilter {
            query: Some(q.into()),
            ..all()
        };
        let db = db.clone();
        async move { db.list_tasks(f, 50).await.unwrap() }
    };
    let hit = find("zebra").await;
    assert_eq!(hit.len(), 1);
    assert_eq!(hit[0].text, "first");
    // the message itself still matches, and a word nowhere matches nothing
    assert_eq!(find("second").await.len(), 1);
    assert!(find("giraffe").await.is_empty());
}

// FR-act-16
#[tokio::test]
async fn only_clicks_at_a_point_of_the_screen_count_as_clicks_on_coordinates() {
    let db = Db::open(&temp_dir("tasks-clicks")).unwrap();
    start(&db, 1, 10, "x").await;
    let calls = [
        ("computer", json!({ "action": "click", "x": 1, "y": 2 })),
        ("computer", json!({ "action": "click", "x": 1, "y": 2 })),
        ("computer", json!({ "action": "click", "id": 5 })),
        ("computer", json!({ "action": "click", "name": "Save" })),
        ("computer", json!({ "action": "type", "text": "x" })),
        ("browser", json!({ "action": "click", "id": 3 })),
    ];
    for (i, (name, args)) in calls.into_iter().enumerate() {
        let body = json!({ "id": i.to_string(), "name": name, "kind": "run", "args": args });
        ev(&db, 1, 10, "tool.call", body).await;
    }
    let r = db.usage_report(0, i64::MAX / 2, 0).await.unwrap();
    let clicks = r.tools.iter().find(|t| t.tool == "click").unwrap();
    assert_eq!(clicks.n, 2);
}
