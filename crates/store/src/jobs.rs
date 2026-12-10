//! The background job table (wiki 20 ARCH-8): when each job runs next, how
//! many runs in a row failed, and whether it is paused, kept across restarts.
//! Pausing and going on write their event in the same transaction.

#[cfg(test)]
mod tests;

use rusqlite::{OptionalExtension, Row, params};

use crate::events::insert_in;
use crate::{Db, NewEvent, Result};

/// One background job.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Job {
    /// What kind (`flow`: a scheduled workflow).
    pub kind: String,
    /// What it is about (the workflow's id).
    pub ref_id: i64,
    /// Its rule as set, JSON text.
    pub rule: String,
    /// When the rule was set (ms); every N counts from here.
    pub anchor_ms: i64,
    /// The next time (ms); `None` when it never comes round again.
    pub next_ms: Option<i64>,
    /// When it was paused (ms), if it is.
    pub paused_ms: Option<i64>,
    /// Why it was paused (`@i18n:` text; empty when the person paused it).
    pub paused_why: String,
    /// Runs in a row that failed.
    pub fails: i64,
    /// When it last came round (ms).
    pub last_ms: Option<i64>,
}

const COLUMNS: &str =
    "kind, ref_id, rule, anchor_ms, next_ms, paused_ms, paused_why, fails, last_ms";

fn job_of(r: &Row<'_>) -> rusqlite::Result<Job> {
    Ok(Job {
        kind: r.get(0)?,
        ref_id: r.get(1)?,
        rule: r.get(2)?,
        anchor_ms: r.get(3)?,
        next_ms: r.get(4)?,
        paused_ms: r.get(5)?,
        paused_why: r.get(6)?,
        fails: r.get(7)?,
        last_ms: r.get(8)?,
    })
}

impl Db {
    /// Every job of a kind.
    pub async fn jobs(&self, kind: &str) -> Result<Vec<Job>> {
        let kind = kind.to_owned();
        self.read(move |c| {
            let mut st = c.prepare(&format!(
                "SELECT {COLUMNS} FROM jobs WHERE kind = ?1 ORDER BY ref_id"
            ))?;
            let rows = st.query_map([kind], job_of)?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }

    /// Every job of every kind, by kind and then what it is about.
    pub async fn all_jobs(&self) -> Result<Vec<Job>> {
        self.read(move |c| {
            let mut st = c.prepare(&format!("SELECT {COLUMNS} FROM jobs ORDER BY kind, ref_id"))?;
            let rows = st.query_map([], job_of)?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }

    /// One job.
    pub async fn job(&self, kind: &str, ref_id: i64) -> Result<Option<Job>> {
        let kind = kind.to_owned();
        self.read(move |c| {
            Ok(c.query_row(
                &format!("SELECT {COLUMNS} FROM jobs WHERE kind = ?1 AND ref_id = ?2"),
                params![kind, ref_id],
                job_of,
            )
            .optional()?)
        })
        .await
    }

    /// Set a job's rule: a new rule starts counting from `anchor_ms` with
    /// `next_ms` next; a pause and the failures in a row are kept.
    pub async fn set_job(
        &self,
        kind: &str,
        ref_id: i64,
        rule: &str,
        anchor_ms: i64,
        next_ms: Option<i64>,
    ) -> Result<()> {
        let (kind, rule) = (kind.to_owned(), rule.to_owned());
        self.write(move |c| {
            c.execute(
                "INSERT INTO jobs (kind, ref_id, rule, anchor_ms, next_ms) VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT (kind, ref_id) DO UPDATE SET
                     rule = excluded.rule, anchor_ms = excluded.anchor_ms, next_ms = excluded.next_ms",
                params![kind, ref_id, rule, anchor_ms, next_ms],
            )?;
            Ok(())
        })
        .await
    }

    /// The job came round at `last_ms`; it is next at `next_ms`.
    pub async fn job_came(
        &self,
        kind: &str,
        ref_id: i64,
        last_ms: i64,
        next_ms: Option<i64>,
    ) -> Result<()> {
        let kind = kind.to_owned();
        self.write(move |c| {
            c.execute(
                "UPDATE jobs SET last_ms = ?3, next_ms = ?4 WHERE kind = ?1 AND ref_id = ?2",
                params![kind, ref_id, last_ms, next_ms],
            )?;
            Ok(())
        })
        .await
    }

    /// A run of the job ended: a failure adds one to the failures in a row,
    /// anything else clears them. The new count.
    pub async fn job_ended(&self, kind: &str, ref_id: i64, failed: bool) -> Result<i64> {
        let kind = kind.to_owned();
        self.write(move |c| {
            let sql = if failed {
                "UPDATE jobs SET fails = fails + 1 WHERE kind = ?1 AND ref_id = ?2"
            } else {
                "UPDATE jobs SET fails = 0 WHERE kind = ?1 AND ref_id = ?2"
            };
            c.execute(sql, params![kind, ref_id])?;
            let n: Option<i64> = c
                .query_row(
                    "SELECT fails FROM jobs WHERE kind = ?1 AND ref_id = ?2",
                    params![kind, ref_id],
                    |r| r.get(0),
                )
                .optional()?;
            Ok(n.unwrap_or(0))
        })
        .await
    }

    /// Pause a job (with why) and log `event` with it. `false` if there is
    /// no such job or it was paused already.
    pub async fn pause_job(
        &self,
        kind: &str,
        ref_id: i64,
        why: &str,
        event: NewEvent,
    ) -> Result<bool> {
        let (kind, why) = (kind.to_owned(), why.to_owned());
        let notify = self.inner.notify.clone();
        self.write(move |c| {
            let tx = c.transaction()?;
            let n = tx.execute(
                "UPDATE jobs SET paused_ms = ?3, paused_why = ?4
                 WHERE kind = ?1 AND ref_id = ?2 AND paused_ms IS NULL",
                params![kind, ref_id, crate::settings::now_ms(), why],
            )?;
            if n == 0 {
                return Ok(false);
            }
            let seq = insert_in(&tx, &event)?.0;
            tx.commit()?;
            let _ = notify.send(seq);
            Ok(true)
        })
        .await
    }

    /// Let a paused job go on, next at `next_ms`; its failures in a row are
    /// cleared. Logs `event`. `false` if it was not paused.
    pub async fn resume_job(
        &self,
        kind: &str,
        ref_id: i64,
        next_ms: Option<i64>,
        event: NewEvent,
    ) -> Result<bool> {
        let kind = kind.to_owned();
        let notify = self.inner.notify.clone();
        self.write(move |c| {
            let tx = c.transaction()?;
            let n = tx.execute(
                "UPDATE jobs SET paused_ms = NULL, paused_why = '', fails = 0, next_ms = ?3
                 WHERE kind = ?1 AND ref_id = ?2 AND paused_ms IS NOT NULL",
                params![kind, ref_id, next_ms],
            )?;
            if n == 0 {
                return Ok(false);
            }
            let seq = insert_in(&tx, &event)?.0;
            tx.commit()?;
            let _ = notify.send(seq);
            Ok(true)
        })
        .await
    }

    /// Take a job away.
    pub async fn drop_job(&self, kind: &str, ref_id: i64) -> Result<()> {
        let kind = kind.to_owned();
        self.write(move |c| {
            c.execute(
                "DELETE FROM jobs WHERE kind = ?1 AND ref_id = ?2",
                params![kind, ref_id],
            )?;
            Ok(())
        })
        .await
    }
}
