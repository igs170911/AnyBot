//! NFR-act-2: with 10 million events the task page and the steps of a task
//! come back within 200 ms, and with a year of data so do the everyday reads, four at once. Run with `make perf` (release).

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
    for t in [t1, t2, t3, t4, t5, t6] {
        assert!(t < LIMIT, "{t:?} is over {LIMIT:?}");
    }
}

/// Tasks of a busy year.
const YEAR: i64 = 25_000;

/// A year of tasks in 500 conversations of 20 Bots: a message, four calls with a long result, a
/// reply and an end for each, and 5,000 notes.
async fn a_year(db: &Db) {
    for n in 0..20 {
        let name = format!("bot {n}");
        let face = anybot_core::face_from_name(&name);
        let b = crate::NewBot {
            name,
            description: String::new(),
            instructions: String::new(),
            face,
            pinned: true,
            sort: None,
            group_id: None,
        };
        let id = db.create_bot(b).await.unwrap().id;
        for _ in 0..25 {
            db.create_thread(id).await.unwrap();
        }
    }
    let conn = Connection::open(db.path()).unwrap();
    conn.busy_timeout(Duration::from_secs(30)).unwrap();
    conn.execute_batch(&format!(
        "PRAGMA synchronous = OFF;
         WITH RECURSIVE n(i) AS (SELECT 0 UNION ALL SELECT i + 1 FROM n WHERE i < {YEAR} * 11 - 1)
         INSERT INTO events (at_ms, bot_id, thread_id, turn_id, step, kind, actor, body, v)
         SELECT 1700000000000 + i * 1000, t.bot_id, t.id, 1, i % 11,
                CASE i % 11 WHEN 0 THEN 'chat.user' WHEN 9 THEN 'text.done' WHEN 10 THEN 'turn.ended'
                  ELSE CASE i % 2 WHEN 0 THEN 'tool.call' ELSE 'tool.finished' END END,
                'bot',
                CASE WHEN i % 11 IN (0, 9) THEN json_object('text', '整理報告 ' || hex(randomblob(40)))
                  ELSE json_object('id', 'c' || i, 'name', 'read_file', 'text', hex(randomblob(700))) END, 1
         FROM n JOIN (SELECT id, bot_id, row_number() OVER (ORDER BY id) - 1 AS at FROM threads) t
           ON t.at = i / 11 % 500;
         INSERT INTO tasks (id, bot_id, thread_id, text, started_ms, last_ms, ended_ms, status, rank, steps, reads)
         SELECT seq, bot_id, thread_id, json_extract(body, '$.text'), at_ms, at_ms, at_ms, 'done', 2, 4, 4
         FROM events WHERE kind = 'chat.user';
         WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 5000)
         INSERT INTO notes (title, title_key, kind, scope, owner_bot, by, created_ms, updated_ms)
         SELECT 'note ' || i, 'note ' || i, 'topic', 'bot', i % 20 + 1, 'user', i, i FROM n;
         INSERT INTO note_versions (note_id, body, by, created_ms)
         SELECT id, hex(randomblob(400)), 'user', 1 FROM notes;"
    ))
    .unwrap();
}

/// Four at once, a few times over: 95 in 100 of `f` end within [`LIMIT`].
async fn four_at_once<F, T>(what: &str, f: impl Fn() -> F)
where
    F: Future<Output = T> + Send + 'static,
    T: Send + 'static,
{
    let mut all = Vec::new();
    for _ in 0..10 {
        let one = || {
            let read = f();
            tokio::spawn(async move {
                let start = Instant::now();
                read.await;
                start.elapsed()
            })
        };
        for t in [one(), one(), one(), one()] {
            all.push(t.await.unwrap());
        }
    }
    all.sort();
    let (mid, p95) = (all[all.len() / 2], all[all.len() * 95 / 100]);
    println!("{what}: median {mid:?}, p95 {p95:?}");
    assert!(p95 < LIMIT, "{what}: {p95:?} is over {LIMIT:?}");
}

// The goal of 2026-12-24: with a year of data and four at once, 95 in 100 of the everyday reads
// come back within 200 ms.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "perf: run with `make perf`"]
async fn a_year_of_data_is_quick_for_four_at_once() {
    let db = Db::open(&temp_dir("perf-year")).unwrap();
    a_year(&db).await;
    // a text everywhere, one nowhere, and two characters of each
    for q in ["read_file", "qqzzxx", "報告", "龜鱉"] {
        four_at_once(&format!("task search {q}"), || {
            let f = TaskFilter {
                query: Some(q.to_owned()),
                ..TaskFilter::default()
            };
            let db = db.clone();
            async move { db.list_tasks(f, 50).await.unwrap() }
        })
        .await;
    }
    four_at_once("the Bots' last lines", || {
        let db = db.clone();
        async move { db.bot_activity().await.unwrap() }
    })
    .await;
    four_at_once("the notes", || {
        let (db, f) = (db.clone(), crate::MemFilter::default());
        let f = crate::MemFilter {
            limit: Some(500),
            ..f
        };
        async move { db.memory_list(f).await.unwrap() }
    })
    .await;
    four_at_once("message search", || {
        let db = db.clone();
        async move { db.search_messages("報告", None, 30).await.unwrap() }
    })
    .await;
}
