//! The size the upkeep keeps under its cap is always the size of what is stored (INV-event-9).

use proptest::prelude::*;
use rusqlite::params;

use super::detail_bytes;
use crate::Db;
use crate::test_support::temp_dir;

const KINDS: [&str; 3] = ["step.prompt", "tool.finished", "chat.user"];

#[derive(Debug, Clone)]
enum Op {
    Add(usize, String),
    Change(usize, usize, String),
    Remove(usize),
}

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        3 => (0..KINDS.len(), "[a-z語]{0,9}").prop_map(|(k, b)| Op::Add(k, b)),
        2 => (0usize..20, 0..KINDS.len(), "[a-z語]{0,9}").prop_map(|(n, k, b)| Op::Change(n, k, b)),
        1 => (0usize..20).prop_map(Op::Remove),
    ]
}

fn nth(c: &rusqlite::Connection, n: usize) -> rusqlite::Result<Option<i64>> {
    let all: Vec<i64> = c
        .prepare("SELECT seq FROM events ORDER BY seq")?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(all.get(n % all.len().max(1)).copied())
}

// INV-event-9: whatever was written, changed (its body or its kind) or removed, the size the
// upkeep reads is the size of the step prompts and tool results stored, as adding them up says.
#[test]
fn the_kept_size_is_always_what_adding_up_says() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    proptest!(ProptestConfig::with_cases(48), |(ops in prop::collection::vec(op(), 1..30))| {
        let db = Db::open(&temp_dir("detail-size-prop")).unwrap();
        rt.block_on(async {
            for o in ops {
                db.write(move |c| {
                    match o {
                        Op::Add(k, b) => {
                            c.execute(
                                "INSERT INTO events (at_ms, thread_id, kind, actor, body, v)
                                 VALUES (1, 1, ?1, 'bot', ?2, 1)",
                                params![KINDS[k], b],
                            )?;
                        }
                        Op::Change(n, k, b) => {
                            if let Some(seq) = nth(c, n)? {
                                c.execute(
                                    "UPDATE events SET kind = ?1, body = ?2 WHERE seq = ?3",
                                    params![KINDS[k], b, seq],
                                )?;
                            }
                        }
                        Op::Remove(n) => {
                            if let Some(seq) = nth(c, n)? {
                                c.execute("DELETE FROM events WHERE seq = ?1", [seq])?;
                            }
                        }
                    }
                    Ok(())
                })
                .await
                .unwrap();
                let (kept, sum) = db
                    .read(|c| {
                        let sum: i64 = c.query_row(
                            "SELECT COALESCE(SUM(length(body)), 0) FROM events
                             WHERE kind IN ('step.prompt', 'tool.finished')",
                            [],
                            |r| r.get(0),
                        )?;
                        Ok((detail_bytes(c)?, sum))
                    })
                    .await
                    .unwrap();
                assert_eq!(kept, sum);
            }
        });
    });
}
