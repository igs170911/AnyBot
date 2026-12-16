//! Prompts written as what was added to the one before come back whole, also after the oldest
//! rows are removed by the upkeep.

use proptest::prelude::*;
use rusqlite::{Connection, params};
use serde_json::{Value, json};

use super::*;

fn msg(id: usize) -> Value {
    json!({ "role": "user", "parts": [{ "type": "text", "text": format!("message {id}") }] })
}

/// A body as the agent writes it: the part of `full` that differs from `prev` (what the last
/// row of the conversation held), or all of it when nothing at the start is the same.
fn body(prev: Option<(i64, i64, &[Value])>, turn: i64, step: i64, full: &[Value]) -> String {
    let same = prev.map_or(0, |(_, _, p)| {
        p.iter().zip(full).take_while(|(a, b)| a == b).count()
    });
    match prev {
        Some((pt, ps, _)) if same > 0 => {
            let mut after = json!({ "step": ps, "len": same });
            if pt != turn {
                after["turn"] = json!(pt);
            }
            json!({ "step": step, "messages": &full[same..], "after": after }).to_string()
        }
        _ => json!({ "step": step, "messages": full }).to_string(),
    }
}

#[derive(Debug, Clone)]
enum Op {
    /// The next step of the turn, the prompt only grew.
    Grow(usize),
    /// A new turn: the history is kept up to a point, then something else follows.
    Turn { keep: usize, add: usize },
}

fn ops() -> impl Strategy<Value = Vec<Op>> {
    prop::collection::vec(
        prop_oneof![
            (0usize..4).prop_map(Op::Grow),
            (0usize..8, 0usize..4).prop_map(|(keep, add)| Op::Turn { keep, add }),
        ],
        1..14,
    )
}

fn make(ops: &[Op]) -> Vec<(i64, i64, Vec<Value>)> {
    let (mut turn, mut step, mut next) = (1, 1, 100);
    let mut full: Vec<Value> = (0..3).map(msg).collect();
    let mut out = vec![(turn, step, full.clone())];
    for op in ops {
        match op {
            Op::Grow(n) => {
                step += 1;
                for _ in 0..*n {
                    next += 1;
                    full.push(msg(next));
                }
            }
            Op::Turn { keep, add } => {
                turn += 1;
                step = 1;
                full.truncate(*keep);
                for _ in 0..*add {
                    next += 1;
                    full.push(msg(next));
                }
            }
        }
        out.push((turn, step, full.clone()));
    }
    out
}

fn table() -> Connection {
    let c = Connection::open_in_memory().unwrap();
    c.execute_batch(
        "CREATE TABLE events (seq INTEGER PRIMARY KEY, at_ms INTEGER, thread_id INTEGER,
           turn_id INTEGER, step INTEGER, kind TEXT, body TEXT);",
    )
    .unwrap();
    c
}

fn load(c: &Connection) -> Vec<PromptRow> {
    let mut st = c
        .prepare("SELECT seq, turn_id, step, body FROM events ORDER BY seq")
        .unwrap();
    st.query_map([], |r| {
        Ok(PromptRow {
            seq: r.get(0)?,
            turn: r.get(1)?,
            step: r.get(2)?,
            body: crate::pack::column(r, 3)?,
        })
    })
    .unwrap()
    .map(|r| r.unwrap())
    .collect()
}

proptest! {
    // INV-event-6: a prompt written as a difference reads back as the whole prompt, in the
    // same turn or in a later one, however the history changed between them; and so do the
    // prompts that stay when the oldest ones are removed.
    #[test]
    fn a_prompt_built_on_earlier_ones_reads_back_whole(ops in ops(), cut in 0usize..16) {
        let seq = make(&ops);
        let c = table();
        let mut prev: Option<(i64, i64, &[Value])> = None;
        for (turn, step, full) in &seq {
            let b = body(prev, *turn, *step, full);
            c.execute(
                "INSERT INTO events (at_ms, thread_id, turn_id, step, kind, body)
                 VALUES (1, 7, ?1, ?2, 'step.prompt', ?3)",
                params![turn, step, b],
            ).unwrap();
            prev = Some((*turn, *step, full));
        }
        let rows = load(&c);
        for (i, (_, _, full)) in seq.iter().enumerate() {
            prop_assert_eq!(rebuild(&rows, i), Some(full.clone()));
        }
        let doomed: Vec<i64> = rows.iter().take(cut.min(rows.len() - 1)).map(|r| r.seq).collect();
        rebase_before_delete(&c, &doomed).unwrap();
        for s in &doomed {
            c.execute("DELETE FROM events WHERE seq = ?1", [s]).unwrap();
        }
        let left = load(&c);
        prop_assert_eq!(left.len(), seq.len() - doomed.len());
        for (i, (_, _, full)) in seq.iter().enumerate().skip(doomed.len()) {
            prop_assert_eq!(rebuild(&left, i - doomed.len()), Some(full.clone()));
        }
    }
}

#[test]
fn a_prompt_whose_base_is_gone_is_not_made_up() {
    let c = table();
    let first = json!({ "step": 1, "messages": [msg(1), msg(2)] }).to_string();
    let second =
        json!({ "step": 2, "messages": [msg(3)], "after": { "step": 1, "len": 2 } }).to_string();
    for (step, b) in [(1, first), (2, second)] {
        c.execute(
            "INSERT INTO events (at_ms, thread_id, turn_id, step, kind, body)
             VALUES (1, 7, 1, ?1, 'step.prompt', ?2)",
            params![step, b],
        )
        .unwrap();
    }
    let rows = load(&c);
    assert_eq!(rebuild(&rows, 1).unwrap().len(), 3);
    assert!(rebuild(&rows[1..], 0).is_none());
}
