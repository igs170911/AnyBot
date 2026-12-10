//! State-machine and property tests of the store invariants (docs/INVARIANTS.md):
//! random sequences of operations on the real store against a plain model.

use std::collections::HashSet;
use std::future::Future;

use proptest::prelude::*;

use crate::test_support::temp_dir;
use crate::{Db, NewEvent};

pub(crate) fn run<F: Future<Output = Result<(), TestCaseError>>>(
    f: F,
) -> Result<(), TestCaseError> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| TestCaseError::fail(e.to_string()))?
        .block_on(f)
}

pub(crate) fn failed(e: impl std::fmt::Display) -> TestCaseError {
    TestCaseError::fail(e.to_string())
}

// ---------------------------------------------------------------- events

const KINDS: [&str; 4] = ["test", "chat.user", "text.delta", "text.done"];

#[derive(Debug, Clone)]
enum EventOp {
    Append {
        kind: usize,
        thread: i64,
        turn: i64,
        text: String,
        cid: Option<u8>,
    },
    Read {
        since: u64,
        limit: u32,
    },
    Tidy,
}

fn event_op() -> impl Strategy<Value = EventOp> {
    prop_oneof![
        8 => (0..KINDS.len(), 1i64..3, 1i64..3, ".{0,20}", prop::option::of(0u8..4))
            .prop_map(|(kind, thread, turn, text, cid)| EventOp::Append { kind, thread, turn, text, cid }),
        2 => (0u64..40, 1u32..30).prop_map(|(since, limit)| EventOp::Read { since, limit }),
        1 => Just(EventOp::Tidy),
    ]
}

#[derive(Debug, Clone, PartialEq)]
struct Row {
    seq: u64,
    kind: &'static str,
    thread: i64,
    turn: i64,
    body: String,
    cid: Option<String>,
}

fn new_event(op: &EventOp) -> Option<(NewEvent, Row)> {
    let EventOp::Append {
        kind,
        thread,
        turn,
        text,
        cid,
    } = op
    else {
        return None;
    };
    let body = serde_json::json!({ "text": text }).to_string();
    let mut e = NewEvent::new(KINDS[*kind], "user", body.clone());
    (e.thread_id, e.turn_id) = (Some(*thread), Some(*turn));
    e.client_id = cid.map(|c| format!("c{c}"));
    let row = Row {
        seq: 0,
        kind: KINDS[*kind],
        thread: *thread,
        turn: *turn,
        body,
        cid: e.client_id.clone(),
    };
    Some((e, row))
}

/// What the tidying leaves of the model: a piece of an answer goes once its whole answer is stored.
fn tidied(rows: &mut Vec<Row>) {
    let done: Vec<(i64, i64, u64)> = rows
        .iter()
        .filter(|r| r.kind == "text.done")
        .map(|r| (r.thread, r.turn, r.seq))
        .collect();
    rows.retain(|r| {
        r.kind != "text.delta"
            || !done
                .iter()
                .any(|(t, u, s)| (*t, *u) == (r.thread, r.turn) && *s > r.seq)
    });
}

async fn stored(db: &Db) -> Result<Vec<Row>, TestCaseError> {
    let all = db.read_since(0, 100_000).await.map_err(failed)?;
    Ok(all
        .into_iter()
        .filter_map(|e| {
            let kind = KINDS.iter().find(|k| **k == e.data.kind)?;
            Some(Row {
                seq: e.seq,
                kind,
                thread: e.data.thread_id?,
                turn: e.data.turn_id?,
                body: e.data.body,
                cid: e.data.client_id,
            })
        })
        .collect())
}

async fn step(
    db: &Db,
    model: &mut Vec<Row>,
    high: &mut u64,
    op: &EventOp,
) -> Result<(), TestCaseError> {
    if let Some((e, mut row)) = new_event(op) {
        let known = row
            .cid
            .as_ref()
            .and_then(|c| model.iter().find(|r| r.cid.as_ref() == Some(c)));
        let (seq, fresh) = db.append_if_new(e).await.map_err(failed)?;
        if let Some(old) = known {
            // INV-event-2: the same client id stores once and answers with the first seq
            prop_assert_eq!((seq, fresh), (old.seq, false));
            return Ok(());
        }
        // INV-event-1: seq goes up by one, and never reuses what was removed
        prop_assert!(fresh);
        prop_assert_eq!(seq, *high + 1);
        (row.seq, *high) = (seq, seq);
        model.push(row);
        return Ok(());
    }
    match op {
        EventOp::Read { since, limit } => {
            // INV-event-3: what is read is exactly the events after `since`, oldest first
            let want: Vec<u64> = model
                .iter()
                .filter(|r| r.seq > *since)
                .map(|r| r.seq)
                .take(*limit as usize)
                .collect();
            let got = db.read_since(*since, *limit).await.map_err(failed)?;
            prop_assert_eq!(got.iter().map(|e| e.seq).collect::<Vec<_>>(), want);
        }
        _ => {
            db.tidy_events(i64::MAX / 2, i64::MAX)
                .await
                .map_err(failed)?;
            tidied(model);
        }
    }
    Ok(())
}

proptest! {
    // INV-event-1, INV-event-2, INV-event-3, INV-event-4
    #[test]
    fn the_event_table_follows_the_model(ops in prop::collection::vec(event_op(), 1..40)) {
        run(async {
            let db = Db::open(&temp_dir("inv-events")).map_err(failed)?;
            let start = db.tail_seq().await.map_err(failed)?;
            let (mut model, mut high) = (Vec::new(), start);
            for op in &ops {
                step(&db, &mut model, &mut high, op).await?;
                // INV-event-4: only the pieces of a finished answer are ever removed; every
                // other event is as it was written
                let mut seen = stored(&db).await?;
                seen.retain(|r| r.seq > start);
                prop_assert_eq!(&seen, &model);
            }
            Ok(())
        })?;
    }

    // INV-event-5: appends from many tasks at once each get their own seq, and all of them
    // are read back in seq order (one writer thread).
    #[test]
    fn concurrent_appends_get_distinct_increasing_seqs(n in 2usize..24) {
        run(async {
            let db = Db::open(&temp_dir("inv-concurrent")).map_err(failed)?;
            let start = db.tail_seq().await.map_err(failed)?;
            let tasks: Vec<_> = (0..n)
                .map(|i| {
                    let db = db.clone();
                    tokio::spawn(async move {
                        db.append(NewEvent::new("test", "user", format!("{{\"text\":\"{i}\"}}"))).await
                    })
                })
                .collect();
            let mut seqs = Vec::new();
            for t in tasks {
                seqs.push(t.await.map_err(failed)?.map_err(failed)?);
            }
            let unique: HashSet<_> = seqs.iter().collect();
            prop_assert_eq!(unique.len(), n);
            seqs.sort_unstable();
            prop_assert_eq!(seqs, (start + 1..=start + n as u64).collect::<Vec<_>>());
            let read = db.read_since(start, 1000).await.map_err(failed)?;
            prop_assert!(read.windows(2).all(|w| w[0].seq < w[1].seq));
            prop_assert_eq!(read.len(), n);
            Ok(())
        })?;
    }
}
