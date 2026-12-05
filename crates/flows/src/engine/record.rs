//! Writing a run's events (`flow.run`, `flow.step`) and reading its cards back.

use std::collections::BTreeMap;

use anybot_store::{Db, NewEvent};
use serde_json::{Value, json};

use super::plan::Seen;
use crate::graph::{NodeId, Port};

/// Text the web translates: `@i18n:{"code":…,"params":…}`.
pub(crate) fn coded(code: &str, params: &Value) -> String {
    format!("@i18n:{}", json!({ "code": code, "params": params }))
}

/// Append a `flow.run` event; its seq.
pub(crate) async fn run_event(db: &Db, body: Value) -> anybot_store::Result<i64> {
    let seq = db
        .append(NewEvent::new("flow.run", "flow", body.to_string()))
        .await?;
    Ok(i64::try_from(seq).unwrap_or(0))
}

/// A run's new state.
pub(crate) async fn run_state(
    db: &Db,
    run: i64,
    flow: i64,
    state: &str,
    why: Option<&str>,
) -> anybot_store::Result<()> {
    let mut b = json!({ "run_id": run, "flow_id": flow, "state": state });
    if let Some(w) = why {
        b["why"] = json!(w);
    }
    run_event(db, b).await.map(|_| ())
}

/// Append a `flow.step` event for card `node` of `run`; `extra` adds fields.
pub(crate) async fn step(
    db: &Db,
    run: i64,
    node: NodeId,
    state: &str,
    extra: Value,
) -> anybot_store::Result<()> {
    let mut b = json!({ "run_id": run, "node": node, "state": state });
    if let (Some(m), Value::Object(x)) = (b.as_object_mut(), extra) {
        m.extend(x);
    }
    db.append(NewEvent::new("flow.step", "flow", b.to_string()))
        .await
        .map(|_| ())
}

/// The run's cards as the plan reads them.
pub(crate) async fn seen(db: &Db, run: i64) -> anybot_store::Result<BTreeMap<NodeId, Seen>> {
    Ok(db
        .flow_steps(run)
        .await?
        .into_iter()
        .map(|s| {
            let port = match s.port.as_deref() {
                Some("yes") => Some(Port::Yes),
                Some("no") => Some(Port::No),
                _ => None,
            };
            let seen = Seen {
                state: s.state,
                port,
                output: s.output,
                files: s.files,
                thread_id: s.thread_id,
            };
            (u64::try_from(s.node).unwrap_or(0), seen)
        })
        .collect())
}
