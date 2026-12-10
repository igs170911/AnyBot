//! The events of the threads read lately, kept decoded: reading a long thread again only
//! reads the events after the newest one kept. Whether the kept ones are still what the file
//! holds is told by `thread_rewrites` (migration 0074), which triggers count up whenever a stored
//! event of the thread is changed or removed; then the thread is read whole again.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use rusqlite::{Connection, OptionalExtension, params};

use super::from_seq;
use crate::error::Result;
use crate::events::{COLUMNS, from_row};
use crate::{Db, Event};

/// Bytes of bodies kept for all threads together; the threads read longest ago go first.
const BUDGET: usize = 256 * 1024 * 1024;
/// What one event costs besides its body.
const OVERHEAD: usize = 160;

/// A thread's events as a reader sees them: all but the text pieces and the step prompts,
/// oldest first.
#[derive(Debug, Clone)]
pub struct ThreadLog {
    /// The events, oldest first.
    pub events: Arc<Vec<Event>>,
    /// Changes the more times stored events of the thread were changed or removed; the same
    /// value means the events are the ones read before, maybe with newer ones after them.
    pub rewrites: i64,
}

#[derive(Debug)]
struct Kept {
    log: ThreadLog,
    bytes: usize,
    used: u64,
}

/// The kept threads.
#[derive(Debug, Default)]
pub(crate) struct Logs {
    kept: Mutex<(HashMap<i64, Kept>, u64)>,
}

fn size(events: &[Event]) -> usize {
    events.iter().map(|e| e.data.body.len() + OVERHEAD).sum()
}

fn rewrites(conn: &Connection, thread: i64) -> Result<i64> {
    Ok(conn
        .query_row(
            "SELECT n FROM thread_rewrites WHERE thread_id = ?1",
            [thread],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or(0))
}

fn read_after(conn: &Connection, thread: i64, after: u64) -> Result<Vec<Event>> {
    let mut stmt = conn.prepare_cached(&format!(
        "SELECT {COLUMNS} FROM events
         WHERE thread_id = ?1 AND seq > ?2 AND kind NOT IN ('text.delta', 'step.prompt')
         ORDER BY seq"
    ))?;
    let rows = stmt.query_map(params![thread, from_seq(after)], from_row)?;
    Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
}

impl Logs {
    /// Take what is kept of `thread` out, so it can be grown without copying.
    fn take(&self, thread: i64) -> Option<ThreadLog> {
        let mut g = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        g.0.remove(&thread).map(|k| k.log)
    }

    /// Keep `log` for `thread` unless a newer one was kept meanwhile, then make room.
    fn put(&self, thread: i64, log: &ThreadLog) {
        let bytes = size(&log.events);
        let mut g = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        let (map, tick) = &mut *g;
        let newest = |l: &ThreadLog| (l.rewrites, l.events.last().map_or(0, |e| e.seq));
        if map
            .get(&thread)
            .is_some_and(|k| newest(&k.log) >= newest(log))
        {
            return;
        }
        map.remove(&thread);
        if bytes > BUDGET {
            return;
        }
        *tick += 1;
        let used = *tick;
        let mut total: usize = map.values().map(|k| k.bytes).sum::<usize>() + bytes;
        while total > BUDGET {
            let Some((&old, _)) = map.iter().min_by_key(|(_, k)| k.used) else {
                break;
            };
            total -= map.remove(&old).map_or(0, |k| k.bytes);
        }
        map.insert(
            thread,
            Kept {
                log: log.clone(),
                bytes,
                used,
            },
        );
    }

    /// The thread's events, read on `conn` in one transaction.
    fn read(&self, conn: &Connection, thread: i64) -> Result<ThreadLog> {
        let tx = conn.unchecked_transaction()?;
        let n = rewrites(&tx, thread)?;
        let log = match self.take(thread).filter(|k| k.rewrites == n) {
            Some(mut k) => {
                let last = k.events.last().map_or(0, |e| e.seq);
                let newer = read_after(&tx, thread, last);
                // what was taken out goes back even when the read failed
                let newer = match newer {
                    Ok(v) => v,
                    Err(e) => {
                        self.put(thread, &k);
                        return Err(e);
                    }
                };
                if !newer.is_empty() {
                    Arc::make_mut(&mut k.events).extend(newer);
                }
                k
            }
            None => ThreadLog {
                events: Arc::new(read_after(&tx, thread, 0)?),
                rewrites: n,
            },
        };
        tx.commit()?;
        self.put(thread, &log);
        Ok(log)
    }
}

/// The events of `log` with `from <= seq < before`.
pub(crate) fn range(log: &[Event], from: u64, before: u64) -> &[Event] {
    let a = log.partition_point(|e| e.seq < from);
    let b = log.partition_point(|e| e.seq < before);
    &log[a..b.max(a)]
}

impl Db {
    /// All events of a thread without the text pieces and the step prompts, oldest first,
    /// shared: what [`Db::thread_history`] gives, without copying it. Reading the same thread
    /// again reads only what was added since (unless stored events of it were changed).
    pub async fn thread_log(&self, thread_id: i64) -> Result<ThreadLog> {
        let db = self.clone();
        self.read(move |conn| db.inner.logs.read(conn, thread_id))
            .await
    }
}
