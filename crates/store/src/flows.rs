//! Workflows (wiki 18): the picture of each one, its kept versions, and its
//! runs as worked out from the `flow.run` / `flow.step` events.
//!
//! The picture is JSON text here; `anybot-flows` reads and checks it.

mod calendar;
#[cfg(test)]
mod calendar_tests;
mod hooks;
mod runs;
#[cfg(test)]
mod runs_tests;
#[cfg(test)]
mod tests;
mod watches;

pub use calendar::CalendarRun;
pub use runs::{FlowRun, FlowStep};
pub(crate) use runs::{apply, rebuild};
pub use watches::FlowWatch;

use rusqlite::{Connection, OptionalExtension, Row, Transaction, params};
use serde_json::{Value, json};

use crate::events::insert_in;
use crate::settings::now_ms;
use crate::{Db, NewEvent, Result};

/// Most versions kept per workflow (FR-wf-24).
pub const VERSIONS_KEPT: i64 = 30;

/// A workflow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Flow {
    /// Its number.
    pub id: i64,
    /// Its name.
    pub name: String,
    /// The picture, as JSON text.
    pub graph: String,
    /// When it was made (ms).
    pub created_ms: i64,
    /// When it was last saved (ms).
    pub updated_ms: i64,
}

/// A kept version of a workflow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlowVersion {
    /// Its number.
    pub id: i64,
    /// The workflow.
    pub flow_id: i64,
    /// When it was kept (ms).
    pub at_ms: i64,
    /// The workflow's name then.
    pub name: String,
    /// The picture then, as JSON text.
    pub graph: String,
    /// Why it was kept (`idle`, `closed`, `run`, `bot`, `restore`).
    pub reason: String,
}

/// A Bot changing a workflow with the workflow tool (FR-wf-22): the
/// `flow.changed` it writes names the Bot, its conversation and the cards and
/// notes it touched, so the canvas beside that chat jumps there and lights them.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FlowBy {
    /// The Bot.
    pub bot_id: i64,
    /// The conversation it works in.
    pub thread_id: i64,
    /// The cards and notes it added or changed.
    pub touched: Vec<u64>,
}

const FLOW_COLUMNS: &str = "id, name, graph, created_ms, updated_ms";

fn flow_of(r: &Row<'_>) -> rusqlite::Result<Flow> {
    Ok(Flow {
        id: r.get(0)?,
        name: r.get(1)?,
        graph: r.get(2)?,
        created_ms: r.get(3)?,
        updated_ms: r.get(4)?,
    })
}

fn version_of(r: &Row<'_>) -> rusqlite::Result<FlowVersion> {
    Ok(FlowVersion {
        id: r.get(0)?,
        flow_id: r.get(1)?,
        at_ms: r.get(2)?,
        name: r.get(3)?,
        graph: r.get(4)?,
        reason: r.get(5)?,
    })
}

fn load(c: &Connection, id: i64) -> Result<Option<Flow>> {
    Ok(c.query_row(
        &format!("SELECT {FLOW_COLUMNS} FROM flows WHERE id = ?1 AND deleted_ms IS NULL"),
        [id],
        flow_of,
    )
    .optional()?)
}

/// Log `flow.changed` in the transaction; the seq to announce.
fn changed(tx: &Transaction<'_>, body: &Value) -> Result<u64> {
    changed_by(tx, body.clone(), None)
}

/// [`changed`] by the person, or by a Bot with what it touched.
fn changed_by(tx: &Transaction<'_>, mut body: Value, by: Option<&FlowBy>) -> Result<u64> {
    let Some(by) = by else {
        return Ok(insert_in(tx, &NewEvent::new("flow.changed", "user", body.to_string()))?.0);
    };
    body["touched"] = json!(by.touched);
    let mut e = NewEvent::new("flow.changed", "bot", body.to_string());
    e.bot_id = Some(by.bot_id);
    e.thread_id = Some(by.thread_id);
    Ok(insert_in(tx, &e)?.0)
}

/// Keep what `flow` holds now as a version unless the last one is the same;
/// drop the oldest past [`VERSIONS_KEPT`] that no unfinished run uses.
fn keep(tx: &Transaction<'_>, flow: &Flow, reason: &str) -> Result<i64> {
    let last: Option<(i64, String, String)> = tx
        .query_row(
            "SELECT id, name, graph FROM flow_versions WHERE flow_id = ?1 ORDER BY id DESC LIMIT 1",
            [flow.id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    if let Some((id, name, graph)) = last
        && name == flow.name
        && graph == flow.graph
    {
        return Ok(id);
    }
    tx.execute(
        "INSERT INTO flow_versions (flow_id, at_ms, name, graph, reason) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![flow.id, now_ms(), flow.name, flow.graph, reason],
    )?;
    let id = tx.last_insert_rowid();
    tx.execute(
        "DELETE FROM flow_versions WHERE flow_id = ?1
           AND id NOT IN (SELECT id FROM flow_versions WHERE flow_id = ?1 ORDER BY id DESC LIMIT ?2)
           AND id NOT IN (SELECT version_id FROM flow_runs
                          WHERE version_id IS NOT NULL AND ended_ms IS NULL)",
        params![flow.id, VERSIONS_KEPT],
    )?;
    Ok(id)
}

impl Db {
    /// A new workflow holding `graph`.
    pub async fn create_flow(&self, name: &str, graph: &str) -> Result<Flow> {
        self.create_flow_by(name, graph, None).await
    }

    /// [`Db::create_flow`], by a Bot when `by` is given.
    pub async fn create_flow_by(
        &self,
        name: &str,
        graph: &str,
        by: Option<FlowBy>,
    ) -> Result<Flow> {
        let (name, graph) = (name.trim().to_owned(), graph.to_owned());
        let notify = self.inner.notify.clone();
        self.write(move |c| {
            let tx = c.transaction()?;
            let now = now_ms();
            tx.execute(
                "INSERT INTO flows (name, graph, created_ms, updated_ms) VALUES (?1, ?2, ?3, ?3)",
                params![name, graph, now],
            )?;
            let id = tx.last_insert_rowid();
            let seq = changed_by(&tx, json!({ "flow_id": id, "name": name }), by.as_ref())?;
            tx.commit()?;
            let flow = Flow {
                id,
                name,
                graph,
                created_ms: now,
                updated_ms: now,
            };
            let _ = notify.send(seq);
            Ok(flow)
        })
        .await
    }

    /// Every workflow not deleted, the latest saved first.
    pub async fn list_flows(&self) -> Result<Vec<Flow>> {
        self.read(|c| {
            let mut st = c.prepare(&format!(
                "SELECT {FLOW_COLUMNS} FROM flows WHERE deleted_ms IS NULL ORDER BY updated_ms DESC, id DESC"
            ))?;
            let rows = st.query_map([], flow_of)?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }

    /// One workflow, if it is there.
    pub async fn get_flow(&self, id: i64) -> Result<Option<Flow>> {
        self.read(move |c| load(c, id)).await
    }

    /// Save a new name and picture. `None` if there is no such workflow.
    pub async fn save_flow(&self, id: i64, name: &str, graph: &str) -> Result<Option<Flow>> {
        self.save_flow_by(id, name, graph, None).await
    }

    /// [`Db::save_flow`], by a Bot when `by` is given.
    pub async fn save_flow_by(
        &self,
        id: i64,
        name: &str,
        graph: &str,
        by: Option<FlowBy>,
    ) -> Result<Option<Flow>> {
        let (name, graph) = (name.trim().to_owned(), graph.to_owned());
        let notify = self.inner.notify.clone();
        self.write(move |c| {
            let tx = c.transaction()?;
            let n = tx.execute(
                "UPDATE flows SET name = ?2, graph = ?3, updated_ms = ?4
                 WHERE id = ?1 AND deleted_ms IS NULL",
                params![id, name, graph, now_ms()],
            )?;
            if n == 0 {
                return Ok(None);
            }
            let seq = changed_by(&tx, json!({ "flow_id": id, "name": name }), by.as_ref())?;
            let flow = load(&tx, id)?;
            tx.commit()?;
            let _ = notify.send(seq);
            Ok(flow)
        })
        .await
    }

    /// Delete a workflow (its runs stay in the activity log). `false` if
    /// there was none.
    pub async fn delete_flow(&self, id: i64) -> Result<bool> {
        let notify = self.inner.notify.clone();
        self.write(move |c| {
            let tx = c.transaction()?;
            let n = tx.execute(
                "UPDATE flows SET deleted_ms = ?2 WHERE id = ?1 AND deleted_ms IS NULL",
                params![id, now_ms()],
            )?;
            if n == 0 {
                return Ok(false);
            }
            let seq = changed(&tx, &json!({ "flow_id": id, "deleted": true }))?;
            tx.commit()?;
            let _ = notify.send(seq);
            Ok(true)
        })
        .await
    }

    /// Bring a deleted workflow back (「復原」 after 「已刪除」). `false` if
    /// there was no deleted workflow with that id.
    pub async fn undelete_flow(&self, id: i64) -> Result<bool> {
        let notify = self.inner.notify.clone();
        self.write(move |c| {
            let tx = c.transaction()?;
            let n = tx.execute(
                "UPDATE flows SET deleted_ms = NULL WHERE id = ?1 AND deleted_ms IS NOT NULL",
                [id],
            )?;
            if n == 0 {
                return Ok(false);
            }
            let seq = changed(&tx, &json!({ "flow_id": id }))?;
            tx.commit()?;
            let _ = notify.send(seq);
            Ok(true)
        })
        .await
    }

    /// Keep the workflow as it is now as a version (the same as the last one
    /// is not kept twice); the version's id, `None` if there is no workflow.
    pub async fn keep_flow_version(&self, id: i64, reason: &str) -> Result<Option<i64>> {
        let reason = reason.to_owned();
        self.write(move |c| {
            let tx = c.transaction()?;
            let Some(flow) = load(&tx, id)? else {
                return Ok(None);
            };
            let v = keep(&tx, &flow, &reason)?;
            tx.commit()?;
            Ok(Some(v))
        })
        .await
    }

    /// The kept versions of a workflow, the newest first.
    pub async fn flow_versions(&self, flow_id: i64) -> Result<Vec<FlowVersion>> {
        self.read(move |c| {
            let mut st = c.prepare(
                "SELECT id, flow_id, at_ms, name, graph, reason FROM flow_versions
                 WHERE flow_id = ?1 ORDER BY id DESC",
            )?;
            let rows = st.query_map([flow_id], version_of)?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }

    /// One kept version.
    pub async fn get_flow_version(&self, id: i64) -> Result<Option<FlowVersion>> {
        self.read(move |c| {
            Ok(c.query_row(
                "SELECT id, flow_id, at_ms, name, graph, reason FROM flow_versions WHERE id = ?1",
                [id],
                version_of,
            )
            .optional()?)
        })
        .await
    }

    /// Go back to version `version_id`; what the workflow held just before
    /// is kept as a version first. `None` if either is not there.
    pub async fn restore_flow_version(
        &self,
        flow_id: i64,
        version_id: i64,
    ) -> Result<Option<Flow>> {
        let notify = self.inner.notify.clone();
        self.write(move |c| {
            let tx = c.transaction()?;
            let Some(flow) = load(&tx, flow_id)? else {
                return Ok(None);
            };
            let old: Option<(String, String)> = tx
                .query_row(
                    "SELECT name, graph FROM flow_versions WHERE id = ?1 AND flow_id = ?2",
                    params![version_id, flow_id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            let Some((name, graph)) = old else {
                return Ok(None);
            };
            keep(&tx, &flow, "restore")?;
            tx.execute(
                "UPDATE flows SET name = ?2, graph = ?3, updated_ms = ?4 WHERE id = ?1",
                params![flow_id, name, graph, now_ms()],
            )?;
            let body = json!({ "flow_id": flow_id, "name": name, "restored": version_id });
            let seq = changed(&tx, &body)?;
            let out = load(&tx, flow_id)?;
            tx.commit()?;
            let _ = notify.send(seq);
            Ok(out)
        })
        .await
    }
}
