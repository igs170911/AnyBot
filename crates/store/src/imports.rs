//! Old data imports (wiki 22): batches, the old→new mapping table (FR-mig-6) and writing a whole conversation in one go.

use rusqlite::{OptionalExtension, params};
use serde_json::Value;

use crate::Db;
use crate::error::Result;
use crate::events::{NewEvent, insert_in};
use crate::settings::now_ms;

/// One import.
#[derive(Debug, Clone, PartialEq)]
pub struct ImportBatch {
    /// Its id.
    pub id: i64,
    /// The folder it read (canonical path).
    pub source: String,
    /// Started (ms).
    pub started_ms: i64,
    /// Finished (ms), while not running.
    pub finished_ms: Option<i64>,
    /// `running`, `done`, `failed` or `undone`.
    pub state: String,
    /// The report (JSON).
    pub report: Value,
}

/// One thing an import made: what kind, the old key and the new id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportItem {
    /// `bot`, `provider`, `thread`, `note`, `secret`, `skill`, `file`…
    pub kind: String,
    /// The old thing's key in its folder.
    pub old_key: String,
    /// What it became.
    pub new_id: String,
}

fn batch_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<ImportBatch> {
    let report: String = r.get(5)?;
    Ok(ImportBatch {
        id: r.get(0)?,
        source: r.get(1)?,
        started_ms: r.get(2)?,
        finished_ms: r.get(3)?,
        state: r.get(4)?,
        report: serde_json::from_str(&report).unwrap_or(Value::Null),
    })
}

const BATCH_COLS: &str = "id, source, started_ms, finished_ms, state, report";

impl Db {
    /// Start a batch for `source`.
    pub async fn import_start(&self, source: &str) -> Result<i64> {
        let source = source.to_owned();
        self.write(move |conn| {
            conn.execute(
                "INSERT INTO import_batches (source, started_ms, state) VALUES (?1, ?2, 'running')",
                params![source, now_ms()],
            )?;
            Ok(conn.last_insert_rowid())
        })
        .await
    }

    /// Remember that the old thing `kind`/`old_key` became `new_id` in `batch`.
    pub async fn import_record(
        &self,
        batch: i64,
        kind: &str,
        old_key: &str,
        new_id: &str,
    ) -> Result<()> {
        let (kind, old_key, new_id) = (kind.to_owned(), old_key.to_owned(), new_id.to_owned());
        self.write(move |conn| {
            conn.execute(
                "INSERT OR REPLACE INTO import_items (batch_id, kind, old_key, new_id) VALUES (?1, ?2, ?3, ?4)",
                params![batch, kind, old_key, new_id],
            )?;
            Ok(())
        })
        .await
    }

    /// What an earlier import of `source` (not taken back) made of `kind`/`old_key`.
    pub async fn import_found(
        &self,
        source: &str,
        kind: &str,
        old_key: &str,
    ) -> Result<Option<String>> {
        let (source, kind, old_key) = (source.to_owned(), kind.to_owned(), old_key.to_owned());
        self.read(move |conn| {
            Ok(conn
                .query_row(
                    "SELECT i.new_id FROM import_items i JOIN import_batches b ON b.id = i.batch_id
                     WHERE b.source = ?1 AND i.kind = ?2 AND i.old_key = ?3 AND b.state IN ('done', 'running')
                     ORDER BY b.id DESC LIMIT 1",
                    params![source, kind, old_key],
                    |r| r.get(0),
                )
                .optional()?)
        })
        .await
    }

    /// Everything a batch made, in the order it was made.
    pub async fn import_items(&self, batch: i64) -> Result<Vec<ImportItem>> {
        self.read(move |conn| {
            let mut stmt = conn.prepare(
                "SELECT kind, old_key, new_id FROM import_items WHERE batch_id = ?1 ORDER BY rowid",
            )?;
            let rows = stmt.query_map([batch], |r| {
                Ok(ImportItem {
                    kind: r.get(0)?,
                    old_key: r.get(1)?,
                    new_id: r.get(2)?,
                })
            })?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }

    /// Set a batch's state (and its report, when given).
    pub async fn import_finish(
        &self,
        batch: i64,
        state: &str,
        report: Option<Value>,
    ) -> Result<()> {
        let state = state.to_owned();
        self.write(move |conn| {
            conn.execute(
                "UPDATE import_batches SET state = ?1, finished_ms = ?2,
                   report = COALESCE(?3, report) WHERE id = ?4",
                params![state, now_ms(), report.map(|r| r.to_string()), batch],
            )?;
            Ok(())
        })
        .await
    }

    /// The batches, newest first.
    pub async fn import_batches(&self, limit: u32) -> Result<Vec<ImportBatch>> {
        self.read(move |conn| {
            let mut stmt = conn.prepare(&format!(
                "SELECT {BATCH_COLS} FROM import_batches ORDER BY id DESC LIMIT ?1"
            ))?;
            let rows = stmt.query_map([limit], batch_row)?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }

    /// One batch.
    pub async fn import_batch(&self, id: i64) -> Result<Option<ImportBatch>> {
        self.read(move |conn| {
            Ok(conn
                .query_row(
                    &format!("SELECT {BATCH_COLS} FROM import_batches WHERE id = ?1"),
                    [id],
                    batch_row,
                )
                .optional()?)
        })
        .await
    }

    /// Store `events` in one transaction (a whole imported conversation:
    /// thousands of messages in one write). Returns their seqs.
    pub async fn append_all(&self, events: Vec<NewEvent>) -> Result<Vec<u64>> {
        let notify = self.inner.notify.clone();
        self.write(move |conn| {
            let tx = conn.transaction()?;
            let mut seqs = Vec::with_capacity(events.len());
            for e in &events {
                seqs.push(insert_in(&tx, e)?.0);
            }
            tx.commit()?;
            for s in &seqs {
                let _ = notify.send(*s);
            }
            Ok(seqs)
        })
        .await
    }
}

#[cfg(test)]
mod tests;
