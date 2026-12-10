//! The kept events of a thread are always what the file holds (INV-event-7).

use proptest::prelude::*;
use rusqlite::params;

use crate::events::{COLUMNS, from_row};
use crate::test_support::temp_dir;
use crate::{Db, Event};

#[derive(Debug, Clone)]
enum Op {
    /// A new event of thread 1 or 2, of one of the kinds.
    Add(i64, usize, String),
    /// The body of the n-th stored event changed (the upkeep shortening a result).
    Change(usize, String),
    /// The n-th stored event removed (text pieces by the upkeep, a purge).
    Remove(usize),
    /// The n-th stored event moved to the other thread.
    Move(usize),
    /// Read a thread through the kept events.
    Read(i64),
}

const KINDS: [&str; 5] = [
    "chat.user",
    "tool.finished",
    "text.delta",
    "step.prompt",
    "turn.ended",
];

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        5 => (1i64..3, 0..KINDS.len(), "[a-z]{0,6}").prop_map(|(t, k, b)| Op::Add(t, k, b)),
        2 => (0usize..40, "[a-z]{0,6}").prop_map(|(n, b)| Op::Change(n, b)),
        1 => (0usize..40).prop_map(Op::Remove),
        1 => (0usize..40).prop_map(Op::Move),
        3 => (1i64..3).prop_map(Op::Read),
    ]
}

/// The thread's events straight from the file, as before anything was kept.
async fn direct(db: &Db, thread: i64) -> Vec<Event> {
    db.read(move |c| {
        let mut st = c.prepare(&format!(
            "SELECT {COLUMNS} FROM events WHERE thread_id = ?1
             AND kind NOT IN ('text.delta', 'step.prompt') ORDER BY seq"
        ))?;
        let rows = st.query_map([thread], from_row)?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    })
    .await
    .unwrap()
}

/// The seq of the n-th stored event (wrapping), if there is any.
async fn nth(db: &Db, n: usize) -> Option<i64> {
    db.read(move |c| {
        let all: Vec<i64> = c
            .prepare("SELECT seq FROM events ORDER BY seq")?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        Ok((!all.is_empty()).then(|| all[n % all.len()]))
    })
    .await
    .unwrap()
}

async fn sql(db: &Db, q: &'static str, a: String, seq: i64) {
    db.write(move |c| Ok(c.execute(q, params![a, seq])?))
        .await
        .unwrap();
}

async fn apply(db: &Db, op: Op) {
    match op {
        Op::Add(thread, k, body) => {
            db.write(move |c| {
                Ok(c.execute(
                    "INSERT INTO events (at_ms, thread_id, turn_id, kind, actor, body, v)
                     VALUES (1, ?1, 1, ?2, 'bot', ?3, 1)",
                    params![thread, KINDS[k], body],
                )?)
            })
            .await
            .unwrap();
        }
        Op::Change(n, body) => {
            if let Some(seq) = nth(db, n).await {
                sql(db, "UPDATE events SET body = ?1 WHERE seq = ?2", body, seq).await;
            }
        }
        Op::Remove(n) => {
            if let Some(seq) = nth(db, n).await {
                let q = "DELETE FROM events WHERE seq = ?2 AND ?1 = ?1";
                sql(db, q, String::new(), seq).await;
            }
        }
        Op::Move(n) => {
            if let Some(seq) = nth(db, n).await {
                let q = "UPDATE events SET thread_id = 3 - thread_id WHERE seq = ?2 AND ?1 = ?1";
                sql(db, q, String::new(), seq).await;
            }
        }
        Op::Read(thread) => {
            db.thread_log(thread).await.unwrap();
        }
    }
}

// INV-event-7: whatever was appended, changed, removed or moved in between, a thread read
// through the kept events is exactly the thread read straight from the file, and so are its ranges.
#[test]
fn kept_events_are_always_what_the_file_holds() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    proptest!(ProptestConfig::with_cases(48), |(ops in prop::collection::vec(op(), 1..40))| {
        let db = Db::open(&temp_dir("thread-log-prop")).unwrap();
        rt.block_on(async {
            for o in ops {
                apply(&db, o).await;
                for t in 1..3 {
                    let want = direct(&db, t).await;
                    assert_eq!(db.thread_history(t).await.unwrap(), want);
                    let mid = want.get(want.len() / 2).map_or(0, |e| e.seq);
                    let upto: Vec<Event> = want.iter().filter(|e| e.seq <= mid).cloned().collect();
                    assert_eq!(db.thread_history_upto(t, mid).await.unwrap(), upto);
                    let from: Vec<Event> = want.iter().filter(|e| e.seq >= mid).cloned().collect();
                    assert_eq!(db.thread_range(t, mid, u64::MAX).await.unwrap(), from);
                }
            }
        });
    });
}
