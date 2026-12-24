//! The activity search finds through the index exactly what reading every body found.

use proptest::prelude::*;
use rusqlite::params;
use serde_json::json;

use super::{MATCH_ANY, start_of_piece};
use crate::tasks::list::in_json;
use crate::test_support::temp_dir;
use crate::threads::like_pattern;
use crate::{Db, NewEvent, TaskFilter};

#[derive(Debug, Clone)]
enum Op {
    /// A message that starts a task in thread 10 or 11.
    Start(i64, String),
    /// The turn of the running task ended.
    End(i64),
    /// A tool call of the running task with this text in it.
    Call(i64, String),
    /// A piece of streamed text (never searched).
    Piece(i64, String),
    /// The n-th event's body changed (the upkeep shortening a result).
    Change(usize, String),
    /// The n-th event removed.
    Remove(usize),
    /// A long result of the running task, kept compressed.
    Result(i64, String),
    /// A long result written as text, as before compression existed.
    OldResult(i64, String),
    /// The upkeep compressing what was written as text.
    Squeeze,
}

/// A result long enough to be kept compressed, with `w` in the middle of it.
fn long(w: &str) -> serde_json::Value {
    let pad = "y".repeat(2100);
    json!({ "id": "a", "name": "shell", "outcome": "done", "text": format!("{pad}{w}{pad}") })
}

fn words() -> impl Strategy<Value = String> {
    "[abAä中文%_\\\\ ]{0,7}"
}

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        2 => (10i64..12, words()).prop_map(|(t, w)| Op::Start(t, w)),
        3 => (10i64..12).prop_map(Op::End),
        4 => (10i64..12, words()).prop_map(|(t, w)| Op::Call(t, w)),
        1 => (10i64..12, words()).prop_map(|(t, w)| Op::Piece(t, w)),
        1 => (0usize..30, words()).prop_map(|(n, w)| Op::Change(n, w)),
        1 => (0usize..30).prop_map(Op::Remove),
        2 => (10i64..12, words()).prop_map(|(t, w)| Op::Result(t, w)),
        1 => (10i64..12, words()).prop_map(|(t, w)| Op::OldResult(t, w)),
        1 => Just(Op::Squeeze),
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
        Op::End(t) => {
            let end = json!({ "reason": "done", "usage": {} });
            ev(db, t, "turn.ended", end).await;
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
        Op::Result(t, w) => ev(db, t, "tool.finished", long(&w)).await,
        Op::OldResult(t, w) => {
            let body = long(&w).to_string();
            db.write(move |c| {
                Ok(c.execute(
                    "INSERT INTO events (at_ms, bot_id, thread_id, turn_id, kind, actor, body, v)
                     VALUES (1, 1, ?1, 1, 'tool.finished', 'bot', ?2, 1)",
                    params![t, body],
                )?)
            })
            .await
            .unwrap();
        }
        Op::Squeeze => {
            db.write(|c| crate::pack::pack_old(c, 100)).await.unwrap();
        }
    }
}

/// The tasks whose message or events hold `q`, every body read (as before the index).
async fn scanned(db: &Db, q: &str) -> Vec<i64> {
    let (text, body) = (like_pattern(q), in_json(q));
    db.read(move |c| {
        let sql = format!(
            "SELECT t.id FROM tasks t WHERE {} ORDER BY t.rank, t.id DESC",
            MATCH_ANY.replace("?L", "?1").replace("?B", "?2")
        );
        let mut st = c.prepare(&sql)?;
        let rows = st.query_map([text, body], |r| r.get(0))?;
        Ok(rows.collect::<rusqlite::Result<Vec<i64>>>()?)
    })
    .await
    .unwrap()
}

/// The same search page by page, each page as short as `n`.
async fn paged(db: &Db, q: &str, n: u32) -> Vec<i64> {
    let (mut out, mut after) = (Vec::new(), None);
    loop {
        let f = TaskFilter {
            query: Some(q.to_owned()),
            after,
            ..TaskFilter::default()
        };
        let rows = db.list_tasks(f, n).await.unwrap();
        out.extend(rows.iter().map(|r| r.id));
        after = rows.last().map(|r| (r.rank, r.id));
        if rows.len() < n as usize {
            return out;
        }
    }
}

// INV-event-8: the tasks the index finds are the tasks reading every body finds, whatever was
// appended, changed, removed or compressed, for any text (wildcards, escapes, case, letters
// beyond ASCII).
#[test]
fn the_index_finds_the_same_tasks_as_reading_every_body() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    proptest!(ProptestConfig::with_cases(48), |(
        ops in prop::collection::vec(op(), 1..30),
        queries in prop::collection::vec("[abAä中文%_\\\\ ]{1,6}", 1..6),
        page in 1u32..4,
    )| {
        let db = Db::open(&temp_dir("task-search-prop")).unwrap();
        rt.block_on(async {
            for o in ops {
                apply(&db, o).await;
            }
            for q in &queries {
                let f = TaskFilter { query: Some(q.clone()), ..TaskFilter::default() };
                let got: Vec<i64> = db.list_tasks(f, 1000).await.unwrap().iter().map(|r| r.id).collect();
                let all = scanned(&db, q).await;
                assert_eq!(got, all, "query {q:?}");
                assert_eq!(paged(&db, q, page).await, all, "query {q:?} by {page}");
            }
        });
    });
}

// A search is for the text itself: a path with backslashes, a quote, a wildcard are found where they
// are written, in the message and inside a tool's arguments, and nothing else is.
#[test]
fn any_text_is_found_where_it_is_written_and_nowhere_else() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let list = |db: &Db, q: &str| {
        let f = TaskFilter {
            query: Some(q.to_owned()),
            ..TaskFilter::default()
        };
        rt.block_on(db.list_tasks(f, 10)).unwrap()
    };
    proptest!(ProptestConfig::with_cases(48), |(w in "[ab7\\\\\"%_]{1,6}")| {
        let db = Db::open(&temp_dir("task-search-literal")).unwrap();
        rt.block_on(async {
            apply(&db, Op::Start(10, format!("see 〈{w}〉"))).await;
            apply(&db, Op::Start(11, "see".to_owned())).await;
            apply(&db, Op::Call(11, format!("cat 〈{w}〉"))).await;
            apply(&db, Op::Start(12, "see 〈zz〉".to_owned())).await;
        });
        let mut found: Vec<i64> = list(&db, &format!("〈{w}〉")).iter().map(|r| r.thread_id).collect();
        found.sort_unstable();
        prop_assert_eq!(found, vec![10, 11], "query {:?}", w);
    });
}

#[tokio::test]
async fn the_other_filters_hold_for_a_word_that_is_everywhere() {
    let db = Db::open(&temp_dir("task-search-filter")).unwrap();
    for (thread, bot) in [(10, 1), (11, 2), (12, 1), (13, 2), (14, 1)] {
        for (kind, body) in [
            ("chat.user", json!({ "text": "go" })),
            (
                "tool.call",
                json!({ "id": "a", "name": "shell", "kind": "run", "args": { "command": "資料整理" } }),
            ),
            ("turn.ended", json!({ "reason": "done", "usage": {} })),
        ] {
            let mut e = NewEvent::new(kind, "bot", body.to_string());
            (e.bot_id, e.thread_id, e.turn_id) = (Some(bot), Some(thread), Some(1));
            db.append(e).await.unwrap();
        }
    }
    for q in ["資", "資料", "資料整理", "shell"] {
        let f = TaskFilter {
            bot_id: Some(1),
            query: Some(q.to_owned()),
            ..TaskFilter::default()
        };
        let rows = db.list_tasks(f, 2).await.unwrap();
        let threads: Vec<i64> = rows.iter().map(|r| r.thread_id).collect();
        assert_eq!(threads, [14, 12], "{q}: the Bot's own, newest first");
    }
}

#[test]
fn a_short_text_goes_to_the_index_only_when_every_place_of_it_starts_a_piece() {
    assert_eq!(start_of_piece("資料").as_deref(), Some("資料"));
    assert_eq!(start_of_piece("資").as_deref(), Some("資"));
    assert_eq!(start_of_piece("Ab").as_deref(), Some("ab"));
    // `1` can be the last but one character of a body, `}` the last; `Ä` is folded its own way
    for q in ["1", "a", "a}", "Äb", "%a", "a ", ""] {
        assert_eq!(start_of_piece(q), None, "{q}");
    }
}
