//! NFR-act-2: with 10 million events the task page and the steps of a task
//! come back within 200 ms. Run with `make perf` (release).

use std::time::{Duration, Instant};

use rusqlite::Connection;

use crate::test_support::temp_dir;
use crate::{Db, TaskFilter};

const EVENTS: i64 = 10_000_000;
const PER_THREAD: i64 = 100;
const LIMIT: Duration = Duration::from_millis(200);

/// Fill the table with `EVENTS` events (100 per conversation: a message, a
/// turn, tool calls and model calls, an end) and the matching tasks.
fn generate(db: &Db) {
    let conn = Connection::open(db.path()).unwrap();
    conn.execute_batch("PRAGMA synchronous = OFF; PRAGMA journal_mode = WAL;")
        .unwrap();
    conn.execute(
        &format!(
            "WITH RECURSIVE n(i) AS (SELECT 0 UNION ALL SELECT i + 1 FROM n WHERE i < {})
             INSERT INTO events (at_ms, bot_id, thread_id, turn_id, step, kind, actor, body, v)
             SELECT 1700000000000 + i * 1000, i / {PER_THREAD} % 5 + 1, i / {PER_THREAD} + 1, 1, i % 10,
                    CASE i % {PER_THREAD}
                      WHEN 0 THEN 'chat.user' WHEN 1 THEN 'turn.started'
                      WHEN 98 THEN 'text.done' WHEN 99 THEN 'turn.ended'
                      ELSE CASE i % 3 WHEN 0 THEN 'tool.call' WHEN 1 THEN 'tool.finished' ELSE 'model.call' END
                    END,
                    'bot',
                    CASE i % {PER_THREAD}
                      WHEN 0 THEN '{{\"text\":\"task number ' || (i / {PER_THREAD}) || '\"}}'
                      ELSE '{{\"id\":\"c' || i || '\",\"name\":\"read_file\",\"kind\":\"read\",\"args\":{{\"path\":\"a.txt\"}},\"outcome\":\"done\",\"text\":\"ok\"}}'
                    END,
                    1
             FROM n",
            EVENTS - 1
        ),
        [],
    )
    .unwrap();
    conn.execute_batch(
        "INSERT INTO tasks (id, bot_id, thread_id, text, started_ms, last_ms, ended_ms, status, rank, steps, reads)
         SELECT seq, bot_id, thread_id, json_extract(body, '$.text'), at_ms, at_ms + 99000, at_ms + 99000,
                CASE WHEN thread_id % 1000 = 0 THEN 'waiting' WHEN thread_id % 1000 = 1 THEN 'running'
                     WHEN thread_id % 7 = 0 THEN 'failed' ELSE 'done' END,
                CASE WHEN thread_id % 1000 = 0 THEN 0 WHEN thread_id % 1000 = 1 THEN 1 ELSE 2 END,
                30, 30
         FROM events WHERE kind = 'chat.user';
         ANALYZE;",
    )
    .unwrap();
}

async fn timed<T>(what: &str, f: impl std::future::Future<Output = T>) -> (T, Duration) {
    let start = Instant::now();
    let out = f.await;
    let took = start.elapsed();
    println!("{what}: {took:?}");
    (out, took)
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "perf: run with `make perf`"]
async fn task_page_is_fast_with_ten_million_events() {
    let dir = temp_dir("perf-tasks");
    let db = Db::open(&dir).unwrap();
    let start = Instant::now();
    generate(&db);
    println!("generated {EVENTS} events in {:?}", start.elapsed());
    let all = TaskFilter::default();
    let (first, t1) = timed("first page", db.list_tasks(all.clone(), 50)).await;
    let first = first.unwrap();
    assert_eq!(first.len(), 50);
    assert_eq!(first[0].status, "waiting", "waiting first");
    let deep = (2, 20_000);
    let after = TaskFilter {
        after: Some(deep),
        ..all.clone()
    };
    let (_, t2) = timed("deep page", db.list_tasks(after, 50)).await;
    let bot = TaskFilter {
        bot_id: Some(3),
        status: Some("failed".into()),
        ..all.clone()
    };
    let (_, t3) = timed("filtered page", db.list_tasks(bot, 50)).await;
    let dated = TaskFilter {
        from_ms: Some(1_700_000_000_000 + 3_000_000_000),
        ..all
    };
    let (_, t4) = timed("dated page", db.list_tasks(dated, 50)).await;
    let mid = first.last().unwrap().id;
    let (d, t5) = timed("task detail", db.task_detail(mid)).await;
    assert!(!d.unwrap().unwrap().steps.is_empty());
    let (_, t6) = timed("chat page", db.thread_page(5_000, u64::MAX, 50)).await;
    let (_, t7) = timed("counts", db.task_counts()).await;
    for t in [t1, t2, t3, t4, t5, t6, t7] {
        assert!(t < LIMIT, "{t:?} is over {LIMIT:?}");
    }
}
