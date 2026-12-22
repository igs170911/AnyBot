//! What cached input costs: by the kind of service, the same on the usage page and in the task list.

use proptest::prelude::*;
use serde_json::json;

use crate::test_support::temp_dir;
use crate::{Db, NewEvent, NewProvider};

const FAR: i64 = i64::MAX / 2;

/// Protocol, agent kind, then what a token read from and written to the cache costs beside a plain input token.
const KINDS: [(&str, Option<&str>, f64, f64); 5] = [
    ("anthropic", None, 0.1, 1.25),
    ("openai", None, 0.5, 1.25),
    ("acp", Some("claude"), 0.1, 2.0),
    ("acp", Some("codex"), 0.5, 1.25),
    // a service that is gone: the highest of each
    ("", None, 0.5, 2.0),
];

fn event(kind: &str, bot: i64, body: &serde_json::Value) -> NewEvent {
    let mut e = NewEvent::new(kind, "bot", body.to_string());
    e.bot_id = Some(bot);
    e.thread_id = Some(bot);
    e.turn_id = Some(1);
    e
}

#[derive(Debug, Clone)]
struct Call {
    kind: usize,
    input: i64,
    output: i64,
    read: i64,
    write: i64,
}

fn call() -> impl Strategy<Value = Call> {
    let n = || 0i64..3_000_000;
    (0..KINDS.len(), n(), n(), n(), n()).prop_map(|(kind, input, output, read, write)| Call {
        kind,
        input,
        output,
        read,
        write,
    })
}

/// Each call is one Bot's one task, at $2 in and $8 out per million.
async fn check(calls: &[Call]) {
    let db = Db::open(&temp_dir("usage-cost-prop")).unwrap();
    let mut ids = Vec::new();
    for (protocol, agent, ..) in KINDS {
        let id = if protocol.is_empty() {
            999
        } else {
            let mut p = NewProvider::api(protocol, protocol, "http://127.0.0.1:1");
            p.agent_kind = agent.map(str::to_owned);
            db.add_provider(p).await.unwrap().id
        };
        db.set_provider_price(id, Some(2.0), Some(8.0))
            .await
            .unwrap();
        ids.push(id);
    }
    let mut tasks = Vec::new();
    for (bot, c) in (1..).zip(calls) {
        let said = event("chat.user", bot, &json!({ "text": "x" }));
        tasks.push(i64::try_from(db.append(said).await.unwrap()).unwrap());
        let used = json!({
            "provider_id": ids[c.kind], "model": "m", "input": c.input, "output": c.output,
            "cache_read": c.read, "cache_write": c.write,
        });
        db.append(event("model.call", bot, &used)).await.unwrap();
        let end = json!({ "reason": "done", "provider_id": ids[c.kind], "model": "m" });
        db.append(event("turn.ended", bot, &end)).await.unwrap();
    }
    let days = db.usage_report(0, FAR, 0).await.unwrap().days;
    for ((bot, c), task) in (1i64..).zip(calls).zip(tasks) {
        let (_, _, read, write) = KINDS[c.kind];
        let input = c.input as f64 + c.read as f64 * read + c.write as f64 * write;
        let want = (input * 2.0 + c.output as f64 * 8.0) / 1e6;
        let page = days.iter().find(|d| d.bot_id == bot).unwrap().cost;
        let row = db.get_task(task).await.unwrap().unwrap();
        assert!(
            (page - want).abs() < 1e-6,
            "usage {page}, want {want}: {c:?}"
        );
        let cost = row.cost.unwrap();
        assert!(
            (cost - want).abs() < 1e-6,
            "task {cost}, want {want}: {c:?}"
        );
        assert_eq!(
            row.input, c.input,
            "the task still says what was read fresh"
        );
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 12, ..ProptestConfig::default() })]
    // INV-usage-2
    #[test]
    fn cached_tokens_cost_what_the_kind_of_service_asks_on_both_pages(
        calls in proptest::collection::vec(call(), 1..6),
    ) {
        tokio::runtime::Runtime::new().unwrap().block_on(check(&calls));
    }
}

fn before(name: &str) -> &'static [crate::db::Migration] {
    let at = crate::MIGRATIONS.iter().position(|m| m.name == name);
    &crate::MIGRATIONS[..at.unwrap()]
}

#[tokio::test]
async fn older_tasks_get_their_cached_tokens_from_the_events() {
    let dir = temp_dir("tasks-cache-mig");
    let old = Db::open_with(&dir, before("0084_task_cache")).unwrap();
    let path = old.path().to_path_buf();
    drop(old);
    {
        let conn = rusqlite::Connection::open(&path).unwrap();
        let put = |thread: i64, kind: &str, body: serde_json::Value| {
            conn.execute(
                "INSERT INTO events (at_ms, bot_id, thread_id, turn_id, step, kind, actor, body, v)
                 VALUES (1, 1, ?1, 1, 1, ?2, 'bot', ?3, 1)",
                rusqlite::params![thread, kind, body.to_string()],
            )
            .unwrap();
            conn.last_insert_rowid()
        };
        let used = |r: i64, w: i64| json!({ "input": 1, "cache_read": r, "cache_write": w });
        let task = |thread: i64| {
            let id = put(thread, "chat.user", json!({ "text": "x" }));
            conn.execute(
                "INSERT INTO tasks (id, bot_id, thread_id, text, started_ms, last_ms, status, rank)
                 VALUES (?1, 1, ?2, 'x', 1, 1, 'done', 2)",
                [id, thread],
            )
            .unwrap();
            id
        };
        assert_eq!(task(10), 1);
        put(10, "model.call", used(100, 10));
        assert_eq!(task(11), 3, "another conversation in between");
        put(10, "model.call", used(200, 20));
        put(11, "model.call", used(7, 0));
        assert_eq!(task(10), 6);
        put(10, "model.call", used(5, 5));
    }
    let db = Db::open(&dir).unwrap();
    let sums = db
        .read(|c| {
            let mut s = c.prepare("SELECT id, cache_read, cache_write FROM tasks ORDER BY id")?;
            let rows = s.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
            Ok(rows.collect::<rusqlite::Result<Vec<(i64, i64, i64)>>>()?)
        })
        .await
        .unwrap();
    assert_eq!(sums, [(1, 300, 30), (3, 7, 0), (6, 5, 5)]);
}
