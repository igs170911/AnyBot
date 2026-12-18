//! Workflow runs and their cards, worked out from the `flow.run` and
//! `flow.step` events inside the transaction that stores each one (and
//! rebuilt from them), so the run log reads one indexed page (FR-wf-19).

use rusqlite::{Connection, OptionalExtension, Row, Transaction, params};
use serde_json::Value;

use crate::{Db, NewEvent, Result};

/// A run that has ended for good.
fn run_over(state: &str) -> bool {
    matches!(state, "done" | "failed" | "stopped")
}

/// A card that has ended.
fn step_over(state: &str) -> bool {
    matches!(state, "done" | "failed" | "skipped" | "stopped")
}

/// One run of a workflow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlowRun {
    /// Its number: the seq of its first `flow.run` event.
    pub id: i64,
    /// The workflow.
    pub flow_id: i64,
    /// The kept version it runs (set when it starts).
    pub version_id: Option<i64>,
    /// Who started it: `manual`, `bot:<id>`, `schedule`, `webhook`.
    pub by: String,
    /// What it started with (handed to the first step).
    pub input: String,
    /// `queued`, `running`, `waiting`, `done`, `failed`, `stopped` or `interrupted`.
    pub state: String,
    /// Why it stopped or failed (`@i18n:` text).
    pub why: String,
    /// When it was asked for (ms).
    pub created_ms: i64,
    /// When it began running (ms).
    pub started_ms: Option<i64>,
    /// When it ended for good (ms).
    pub ended_ms: Option<i64>,
    /// A scheduled run whose answer was the same as the last one (FR-sch-17).
    pub unchanged: bool,
}

/// One card of a run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlowStep {
    /// The run.
    pub run_id: i64,
    /// The card's number.
    pub node: i64,
    /// `running`, `waiting`, `done`, `failed`, `skipped`, `stopped` or `interrupted`.
    pub state: String,
    /// What it handed on.
    pub output: String,
    /// Ids of the files it handed on.
    pub files: Vec<String>,
    /// The conversation a Bot worked in.
    pub thread_id: Option<i64>,
    /// The way a condition took (`yes` / `no`).
    pub port: Option<String>,
    /// Why it failed (`@i18n:` text, or the Bot's own words).
    pub why: String,
    /// When it began (ms).
    pub started_ms: Option<i64>,
    /// When it ended (ms).
    pub ended_ms: Option<i64>,
}

pub(super) const RUN_COLUMNS: &str = "id, flow_id, version_id, by_who, input, state, why, created_ms, started_ms, ended_ms, unchanged";
const STEP_COLUMNS: &str =
    "run_id, node, state, output, files, thread_id, port, why, started_ms, ended_ms";

pub(super) fn run_of(r: &Row<'_>) -> rusqlite::Result<FlowRun> {
    Ok(FlowRun {
        id: r.get(0)?,
        flow_id: r.get(1)?,
        version_id: r.get(2)?,
        by: r.get(3)?,
        input: r.get(4)?,
        state: r.get(5)?,
        why: r.get(6)?,
        created_ms: r.get(7)?,
        started_ms: r.get(8)?,
        ended_ms: r.get(9)?,
        unchanged: r.get(10)?,
    })
}

fn step_of(r: &Row<'_>) -> rusqlite::Result<FlowStep> {
    let files: String = r.get(4)?;
    Ok(FlowStep {
        run_id: r.get(0)?,
        node: r.get(1)?,
        state: r.get(2)?,
        output: r.get(3)?,
        files: serde_json::from_str(&files).unwrap_or_default(),
        thread_id: r.get(5)?,
        port: r.get(6)?,
        why: r.get(7)?,
        started_ms: r.get(8)?,
        ended_ms: r.get(9)?,
    })
}

fn text<'a>(b: &'a Value, k: &str) -> Option<&'a str> {
    b.get(k).and_then(Value::as_str)
}

fn run_event(tx: &Transaction<'_>, seq: u64, at_ms: i64, b: &Value) -> Result<()> {
    let state = text(b, "state").unwrap_or("queued");
    let started = (state == "running").then_some(at_ms);
    let ended = run_over(state).then_some(at_ms);
    let Some(run) = b.get("run_id").and_then(Value::as_i64) else {
        // a run refused (the queue was full) is only an event, not a run
        if state == "refused" {
            return Ok(());
        }
        tx.execute(
            "INSERT OR IGNORE INTO flow_runs
             (id, flow_id, version_id, by_who, input, state, why, created_ms, started_ms, ended_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                seq,
                b.get("flow_id").and_then(Value::as_i64).unwrap_or(0),
                b.get("version_id").and_then(Value::as_i64),
                text(b, "by").unwrap_or("manual"),
                text(b, "input").unwrap_or(""),
                state,
                text(b, "why").unwrap_or(""),
                at_ms,
                started,
                ended
            ],
        )?;
        return Ok(());
    };
    tx.execute(
        "UPDATE flow_runs SET state = ?2,
             why = COALESCE(?3, why),
             version_id = COALESCE(?4, version_id),
             started_ms = COALESCE(started_ms, ?5),
             ended_ms = ?6,
             unchanged = COALESCE(?7, unchanged)
         WHERE id = ?1",
        params![
            run,
            state,
            text(b, "why"),
            b.get("version_id").and_then(Value::as_i64),
            started,
            ended,
            b.get("unchanged").and_then(Value::as_bool)
        ],
    )?;
    Ok(())
}

fn step_event(tx: &Transaction<'_>, at_ms: i64, b: &Value) -> Result<()> {
    let (Some(run), Some(node)) = (
        b.get("run_id").and_then(Value::as_i64),
        b.get("node").and_then(Value::as_i64),
    ) else {
        return Ok(());
    };
    let state = text(b, "state").unwrap_or("running");
    let started = (state == "running").then_some(at_ms);
    let ended = step_over(state).then_some(at_ms);
    let files = b.get("files").map(Value::to_string);
    tx.execute(
        "INSERT INTO flow_steps (run_id, node, state, output, files, thread_id, port, why, started_ms, ended_ms)
         VALUES (?1, ?2, ?3, COALESCE(?4, ''), COALESCE(?5, '[]'), ?6, ?7, COALESCE(?8, ''), ?9, ?10)
         ON CONFLICT (run_id, node) DO UPDATE SET
             state = excluded.state,
             output = COALESCE(?4, output),
             files = COALESCE(?5, files),
             thread_id = COALESCE(?6, thread_id),
             port = COALESCE(?7, port),
             why = COALESCE(?8, why),
             started_ms = COALESCE(started_ms, ?9),
             ended_ms = ?10",
        params![
            run,
            node,
            state,
            text(b, "output"),
            files,
            b.get("thread_id").and_then(Value::as_i64),
            text(b, "port"),
            text(b, "why"),
            started,
            ended
        ],
    )?;
    Ok(())
}

/// Keep `flow_runs` and `flow_steps` up to date with one appended event.
pub(crate) fn apply(tx: &Transaction<'_>, seq: u64, at_ms: i64, e: &NewEvent) -> Result<()> {
    if !matches!(e.kind.as_str(), "flow.run" | "flow.step") {
        return Ok(());
    }
    let b: Value = serde_json::from_str(&e.body).unwrap_or(Value::Null);
    if e.kind == "flow.run" {
        run_event(tx, seq, at_ms, &b)
    } else {
        step_event(tx, at_ms, &b)
    }
}

/// Work the runs and cards out again from the events.
pub(crate) fn rebuild(tx: &Transaction<'_>) -> Result<()> {
    tx.execute("DELETE FROM flow_runs", [])?;
    tx.execute("DELETE FROM flow_steps", [])?;
    let mut st = tx.prepare(&format!(
        "SELECT {} FROM events WHERE kind IN ('flow.run', 'flow.step') ORDER BY seq",
        crate::events::COLUMNS
    ))?;
    let mut rows = st.query([])?;
    while let Some(r) = rows.next()? {
        let ev = crate::events::from_row(r)?;
        apply(tx, ev.seq, ev.at_ms, &ev.data)?;
    }
    Ok(())
}

fn runs_where(c: &Connection, filter: &str, args: &[&dyn rusqlite::ToSql]) -> Result<Vec<FlowRun>> {
    let mut st = c.prepare(&format!(
        "SELECT {RUN_COLUMNS} FROM flow_runs WHERE {filter}"
    ))?;
    let rows = st.query_map(args, run_of)?;
    Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
}

impl Db {
    /// Runs of a workflow, newest first, a page at a time: those before run
    /// `before` (all when `None`), at most `limit`.
    pub async fn flow_runs(
        &self,
        flow_id: i64,
        before: Option<i64>,
        limit: u32,
    ) -> Result<Vec<FlowRun>> {
        let before = before.unwrap_or(i64::MAX);
        self.read(move |c| {
            runs_where(
                c,
                "flow_id = ?1 AND id < ?2 ORDER BY id DESC LIMIT ?3",
                &[&flow_id, &before, &limit.clamp(1, 200)],
            )
        })
        .await
    }

    /// One run.
    pub async fn flow_run(&self, id: i64) -> Result<Option<FlowRun>> {
        self.read(move |c| Ok(runs_where(c, "id = ?1", &[&id])?.into_iter().next()))
            .await
    }

    /// Runs that have not ended for good (queued, running, waiting,
    /// interrupted), oldest first.
    pub async fn unfinished_flow_runs(&self) -> Result<Vec<FlowRun>> {
        self.read(|c| runs_where(c, "ended_ms IS NULL ORDER BY id", &[]))
            .await
    }

    /// The newest run of each workflow (at most one row per `flow_id`).
    pub async fn latest_flow_runs(&self) -> Result<Vec<FlowRun>> {
        self.read(|c| {
            runs_where(
                c,
                "id IN (SELECT MAX(id) FROM flow_runs GROUP BY flow_id)",
                &[],
            )
        })
        .await
    }

    /// The cards of a run, by card number.
    pub async fn flow_steps(&self, run_id: i64) -> Result<Vec<FlowStep>> {
        self.read(move |c| {
            let mut st = c.prepare(&format!(
                "SELECT {STEP_COLUMNS} FROM flow_steps WHERE run_id = ?1 ORDER BY node"
            ))?;
            let rows = st.query_map([run_id], step_of)?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }

    /// What card `node` of the workflow handed on the last time it was done.
    pub async fn last_flow_step(&self, flow_id: i64, node: i64) -> Result<Option<FlowStep>> {
        self.read(move |c| {
            Ok(c.query_row(
                &format!(
                    "SELECT {STEP_COLUMNS} FROM flow_steps
                     WHERE node = ?2 AND state = 'done'
                       AND run_id IN (SELECT id FROM flow_runs WHERE flow_id = ?1)
                     ORDER BY run_id DESC LIMIT 1"
                ),
                params![flow_id, node],
                step_of,
            )
            .optional()?)
        })
        .await
    }

    /// Whether conversation `thread_id` is a card's of a workflow run (a Bot
    /// doing a step or judging a condition).
    pub async fn thread_in_flow(&self, thread_id: i64) -> Result<bool> {
        self.read(move |c| {
            Ok(c.query_row(
                "SELECT EXISTS (SELECT 1 FROM flow_steps WHERE thread_id = ?1)",
                [thread_id],
                |r| r.get(0),
            )?)
        })
        .await
    }
}
