//! The activity search finds through the index exactly what reading every body found.

use proptest::prelude::*;
use rusqlite::params;
use serde_json::json;

use super::list::MATCH_ANY;
use crate::test_support::temp_dir;
use crate::{Db, NewEvent, TaskFilter};

#[derive(Debug, Clone)]
enum Op {
    /// A message that starts a task in thread 10 or 11.
    Start(i64, String),
    /// A tool call of the running task with this text in it.
    Call(i64, String),
    /// A piece of streamed text (never searched).
    Piece(i64, String),
    /// The n-th event's body changed (the upkeep shortening a result).
    Change(usize, String),
    /// The n-th event removed.
    Remove(usize),
}

fn words() -> impl Strategy<Value = String> {
    "[abAä%_\\\\ ]{0,7}"
}

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        2 => (10i64..12, words()).prop_map(|(t, w)| Op::Start(t, w)),
        4 => (10i64..12, words()).prop_map(|(t, w)| Op::Call(t, w)),
        1 => (10i64..12, words()).prop_map(|(t, w)| Op::Piece(t, w)),
        1 => (0usize..30, words()).prop_map(|(n, w)| Op::Change(n, w)),
        1 => (0usize..30).prop_map(Op::Remove),
    ]
}

async fn ev(db: &Db, thread: i64, kind: &str, body: serde_json::Value) {
    let mut e = NewEvent::new(kind, "bot", body.to_string());
    e.bot_id = Some(1);
    e.thread_id = Some(thread);
    e.turn_id = Some(1);
    db.append(e).await.unwrap();
}

async fn raw(db: &Db, q: &'static str, n: usize, text: String) {
    db.write(move |c| {
        let all: Vec<i64> = c
            .prepare("SELECT seq FROM events ORDER BY seq")?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        if let Some(seq) = all.get(n % all.len().max(1)) {
            c.execute(q, params![seq, text])?;
        }
        Ok(())
    })
    .await
    .unwrap();
}

async fn apply(db: &Db, op: Op) {
    match op {
        Op::Start(t, w) => {
            ev(db, t, "chat.user", json!({ "text": w })).await;
            ev(db, t, "turn.started", json!({})).await;
        }
        Op::Call(t, w) => {
            let call =
                json!({ "id": "a", "name": "shell", "kind": "run", "args": { "command": w } });
            ev(db, t, "tool.call", call).await;
        }
        Op::Piece(t, w) => ev(db, t, "text.delta", json!({ "text": w })).await,
        Op::Change(n, w) => {
            let body = json!({ "text": w }).to_string();
            raw(db, "UPDATE events SET body = ?2 WHERE seq = ?1", n, body).await;
        }
        Op::Remove(n) => {
            let q = "DELETE FROM events WHERE seq = ?1 AND ?2 = ?2";
            raw(db, q, n, String::new()).await;
        }
    }
}

/// The tasks whose message or events hold `q`, every body read (as before the index).
async fn scanned(db: &Db, q: &str) -> Vec<i64> {
    let like = format!("%{}%", q.replace('%', "\\%").replace('_', "\\_"));
    db.read(move |c| {
        let sql = format!(
            "SELECT t.id FROM tasks t WHERE {} ORDER BY t.rank, t.id DESC",
            MATCH_ANY.replace('?', "?1")
        );
        let mut st = c.prepare(&sql)?;
        let rows = st.query_map([like], |r| r.get(0))?;
        Ok(rows.collect::<rusqlite::Result<Vec<i64>>>()?)
    })
    .await
    .unwrap()
}

// INV-event-8: the tasks the index finds are the tasks reading every body finds, whatever was
// appended, changed or removed, for any text (wildcards, escapes, case, letters beyond ASCII).
#[test]
fn the_index_finds_the_same_tasks_as_reading_every_body() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    proptest!(ProptestConfig::with_cases(48), |(
        ops in prop::collection::vec(op(), 1..30),
        queries in prop::collection::vec("[abAä%_\\\\ ]{1,6}", 1..6),
    )| {
        let db = Db::open(&temp_dir("task-search-prop")).unwrap();
        rt.block_on(async {
            for o in ops {
                apply(&db, o).await;
            }
            for q in &queries {
                let f = TaskFilter { query: Some(q.clone()), ..TaskFilter::default() };
                let got: Vec<i64> = db.list_tasks(f, 1000).await.unwrap().iter().map(|r| r.id).collect();
                assert_eq!(got, scanned(&db, q).await, "query {q:?}");
            }
        });
    });
}
