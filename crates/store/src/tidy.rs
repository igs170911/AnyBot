//! Keeping the event table from growing without end: what was only needed
//! while it happened, or only to look into a step afterwards, is removed or
//! shortened. Messages, answers, summaries and settings are never touched.

#[cfg(test)]
mod chain_tests;
mod leftovers;
#[cfg(test)]
mod perf_tests;
#[cfg(test)]
mod size_tests;
#[cfg(test)]
mod tests;

use rusqlite::{Connection, params};
use serde_json::Value;

use crate::Db;
use crate::db::space;
use crate::error::Result;

const DAY_MS: i64 = 24 * 3600 * 1000;
/// A step's whole prompt is only read to look into that step: kept this long.
pub const PROMPT_KEEP_DAYS: i64 = 7;
/// A long tool result the conversation has since summarized is shortened after this long.
pub const RESULT_KEEP_DAYS: i64 = 30;
/// A result longer than this is shortened…
const LONG: usize = 4 * 1024;
/// …to this many characters.
const SHORT: usize = 2000;
/// Prompts and results together never take more than this, whatever their age.
pub const DETAIL_CAP: i64 = 200 * 1024 * 1024;
/// Rows per write: the writer is shared with every conversation, so each write stays short.
const BATCH: i64 = 500;
/// Bodies compressed per write (of each kind), and writes per run.
const SQUEEZE_BATCH: i64 = 100;
const SQUEEZE_ROUNDS: usize = 200;
/// Blob files compressed per run: the rest waits for the next hour.
const BLOB_BATCH: usize = 5000;
/// Writes per run of each kind: the rest waits for the next hour.
const ROUNDS: usize = 40;
/// The empty pages of the file are given back when at least this much of it is empty…
/// (the file is in incremental mode: each write frees a megabyte at most, so this is cheap)
const PACK_BYTES: i64 = 1024 * 1024;
/// …and that is at least one part in this many (a tenth: a quarter never came with 42 MB).
const PACK_PART: i64 = 10;
/// Writes of the space going back per run (a megabyte each at most): the rest waits for the next hour.
const RECLAIM_ROUNDS: usize = 1600;
/// The log is copied into the file after this many of them, so it never grows big.
const CHECKPOINT_EVERY: usize = 16;

/// What one run removed.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Tidied {
    /// Pieces of streamed text whose whole answer is stored.
    pub chunks: usize,
    /// Prompts of steps too old to look into.
    pub prompts: usize,
    /// Long tool results cut down to their beginning.
    pub results: usize,
    /// Prompts and results written before compression existed, now compressed.
    pub squeezed: usize,
    /// Blob files written before compression existed, now compressed.
    pub blobs: usize,
    /// Bots deleted more than 30 days ago, removed for good.
    pub bots: usize,
    /// Last looks of deleted workflows and pictures of web pages no answer shows.
    pub leftovers: usize,
    /// Whether empty pages of the file were given back.
    pub packed: bool,
}

/// The pieces of an answer are only there until the whole answer is: a turn
/// stopped by a restart is put back together from them, so one with no
/// `text.done` keeps its pieces.
fn drop_chunks(c: &Connection) -> Result<usize> {
    Ok(c.execute(
        "DELETE FROM events WHERE seq IN (
           SELECT d.seq FROM events d
           WHERE d.kind = 'text.delta' AND EXISTS (
             SELECT 1 FROM events e
             WHERE e.thread_id = d.thread_id AND e.kind = 'text.done'
               AND e.turn_id = d.turn_id AND e.seq > d.seq)
           LIMIT ?1)",
        [BATCH],
    )?)
}

/// The oldest prompts before `before_ms` go; a prompt written as what was added to one of them
/// is first written whole (see `prompt_chain`), so what stays can still be read.
fn drop_prompts(c: &Connection, before_ms: i64) -> Result<usize> {
    const OLDEST: &str = "SELECT seq FROM events WHERE kind = 'step.prompt' AND at_ms < ?1
           ORDER BY seq LIMIT ?2";
    let doomed: Vec<i64> = c
        .prepare_cached(OLDEST)?
        .query_map(params![before_ms, BATCH], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    crate::prompt_chain::rebase_before_delete(c, &doomed)?;
    Ok(c.execute(
        &format!("DELETE FROM events WHERE seq IN ({OLDEST})"),
        params![before_ms, BATCH],
    )?)
}

/// The beginning of a long result, marked as shortened.
fn shortened(body: &str) -> Option<String> {
    let mut v: Value = serde_json::from_str(body).ok()?;
    let text = v.get("text")?.as_str()?;
    let head: String = text.chars().take(SHORT).collect();
    let o = v.as_object_mut()?;
    o.insert("text".to_owned(), Value::String(head));
    o.insert("trimmed".to_owned(), Value::Bool(true));
    o.remove("detail");
    Some(v.to_string())
}

/// Shorten long results older than `before_ms`. With `summarized`, only those the thread's
/// newest summary already covers: the model no longer reads them.
fn shorten_results(c: &mut Connection, before_ms: i64, summarized: bool) -> Result<usize> {
    let covered = if summarized {
        "AND e.seq < (SELECT MAX(json_extract(s.body, '$.keep_from_seq')) FROM events s
                      WHERE s.thread_id = e.thread_id AND s.kind = 'context.summary')"
    } else {
        ""
    };
    // the kind and length terms as written in the index of the long results (migration 0077), so
    // only those are looked through; the body is read, and unpacked, last
    let sql = format!(
        "SELECT e.seq, e.body FROM events e INDEXED BY events_long_results
         WHERE e.kind = 'tool.finished' AND (typeof(e.body) = 'blob' OR length(e.body) > {LONG})
           AND e.at_ms < ?1 {covered}
           AND length(unpack_body(e.body)) > {LONG}
           AND json_extract(unpack_body(e.body), '$.trimmed') IS NULL
         ORDER BY e.seq LIMIT ?2"
    );
    let rows: Vec<(i64, String)> = {
        let mut st = c.prepare_cached(&sql)?;
        let found = st.query_map(params![before_ms, BATCH], |r| {
            Ok((r.get(0)?, crate::pack::column(r, 1)?))
        })?;
        found.collect::<rusqlite::Result<_>>()?
    };
    let tx = c.transaction()?;
    let mut n = 0;
    for (seq, body) in &rows {
        // one that cannot be read is marked too, or it would be found again every hour
        let new = shortened(body).unwrap_or_else(|| r#"{"trimmed":true}"#.to_owned());
        n += tx.execute(
            "UPDATE events SET body = ?1 WHERE seq = ?2",
            params![new, seq],
        )?;
    }
    tx.commit()?;
    Ok(n)
}

/// Size of the prompts and results together, kept up to date by triggers (migration 0076).
fn detail_bytes(c: &Connection) -> Result<i64> {
    Ok(
        c.query_row("SELECT bytes FROM detail_size WHERE id = 1", [], |r| {
            r.get(0)
        })?,
    )
}

fn pack_due(c: &Connection) -> Result<bool> {
    let free: i64 = c.query_row("PRAGMA freelist_count", [], |r| r.get(0))?;
    let pages: i64 = c.query_row("PRAGMA page_count", [], |r| r.get(0))?;
    let size: i64 = c.query_row("PRAGMA page_size", [], |r| r.get(0))?;
    Ok(free * size >= PACK_BYTES && free * PACK_PART >= pages)
}

impl Db {
    /// Give the empty pages of the file back, a few megabytes per write: the writes of
    /// everything else go between them, and the log is emptied as far as it can be
    /// without waiting for a reader. Whether the file is in incremental mode is `db::space`'s
    /// business: in another mode nothing goes back. How many pages went.
    async fn reclaim(&self) -> Result<i64> {
        let mut freed = 0;
        for round in 1..=RECLAIM_ROUNDS {
            let n = self.write(|c| space::reclaim_batch(c)).await?;
            freed += n;
            if n <= 0 {
                break;
            }
            if round % CHECKPOINT_EVERY == 0 {
                self.checkpoint("PASSIVE").await?;
            }
        }
        if freed > 0 {
            // the log is copied into the file bit by bit above, so little is left for this
            self.checkpoint("TRUNCATE").await?;
        }
        Ok(freed)
    }

    /// Copy the log into the file (`mode` is the checkpoint's: `PASSIVE` never waits for a reader).
    async fn checkpoint(&self, mode: &'static str) -> Result<()> {
        self.write(move |c| {
            c.query_row(&format!("PRAGMA wal_checkpoint({mode})"), [], |_| Ok(()))?;
            Ok(())
        })
        .await
    }

    /// Repeat one short write until it finds nothing more, at most [`ROUNDS`] times.
    async fn rounds<F>(&self, f: F) -> Result<usize>
    where
        F: Fn(&mut Connection) -> Result<usize> + Send + Sync + Copy + 'static,
    {
        let mut total = 0;
        for _ in 0..ROUNDS {
            let n = self.write(f).await?;
            total += n;
            if n == 0 {
                break;
            }
        }
        Ok(total)
    }

    /// Compress the bodies written before compression existed, a few at a time: packing is
    /// work for the writer, so each write is short. How many were packed.
    async fn squeeze(&self) -> Result<usize> {
        let mut total = 0;
        for _ in 0..SQUEEZE_ROUNDS {
            let n = self
                .write(|c| crate::pack::pack_old(c, SQUEEZE_BATCH))
                .await?;
            total += n;
            if n == 0 {
                break;
            }
        }
        Ok(total)
    }

    /// Over the cap whatever the age: the oldest prompts go first, then the oldest results.
    /// How many of each went.
    async fn enforce_cap(&self, cap: i64) -> Result<(usize, usize)> {
        let (mut prompts, mut results) = (0, 0);
        for _ in 0..ROUNDS {
            if self.read(detail_bytes).await? <= cap {
                break;
            }
            let p = self.write(|c| drop_prompts(c, i64::MAX)).await?;
            prompts += p;
            if p > 0 {
                continue;
            }
            let r = self.write(|c| shorten_results(c, i64::MAX, false)).await?;
            results += r;
            if r == 0 {
                break;
            }
        }
        Ok((prompts, results))
    }

    /// One run of the upkeep, as of `now_ms`, with at most `cap` bytes of prompts and results.
    pub async fn tidy_events(&self, now_ms: i64, cap: i64) -> Result<Tidied> {
        let mut out = Tidied {
            chunks: self.rounds(|c| drop_chunks(c)).await?,
            ..Tidied::default()
        };
        let prompts_before = now_ms - PROMPT_KEEP_DAYS * DAY_MS;
        let results_before = now_ms - RESULT_KEEP_DAYS * DAY_MS;
        for _ in 0..ROUNDS {
            let n = self.write(move |c| drop_prompts(c, prompts_before)).await?;
            out.prompts += n;
            if n == 0 {
                break;
            }
        }
        for _ in 0..ROUNDS {
            let n = self
                .write(move |c| shorten_results(c, results_before, true))
                .await?;
            out.results += n;
            if n == 0 {
                break;
            }
        }
        let (prompts, results) = self.enforce_cap(cap).await?;
        out.prompts += prompts;
        out.results += results;
        out.bots = self.purge_deleted_bots(now_ms).await?;
        out.leftovers = self.drop_leftovers(now_ms).await?;
        out.squeezed = self.squeeze().await?;
        out.blobs = self.pack_blobs(BLOB_BATCH).await;
        if self.read(pack_due).await? {
            out.packed = self.reclaim().await? > 0;
        }
        Ok(out)
    }
}
