//! Not sending again an operation an earlier turn started and never saw end (R-D): it may
//! already have run, so the model must check the state first instead of repeating it.

use anybot_store::Event;
use serde_json::Value;

use crate::error::Result;
use crate::turn::Turn;

impl Turn<'_> {
    /// The refusal text when this call repeats an unfinished operation of an earlier turn.
    /// Reads are never refused: running them again is harmless.
    pub(super) async fn unresolved_refusal(
        &self,
        kind: Option<&str>,
        name: &str,
        args: &Value,
    ) -> Result<Option<String>> {
        if kind == Some("read") {
            return Ok(None);
        }
        let db = self.agent.db();
        let thread = self.thread.id;
        let calls = db
            .thread_events_of_kind(thread, "tool.call", 0, u64::MAX)
            .await?;
        let started = db
            .thread_events_of_kind(thread, "tool.started", 0, u64::MAX)
            .await?;
        let finished = db
            .thread_events_of_kind(thread, "tool.finished", 0, u64::MAX)
            .await?;
        let reconciled = db
            .thread_events_of_kind(thread, "op.reconciled", 0, u64::MAX)
            .await?;
        let hit = unresolved_among(
            &calls,
            &started,
            &finished,
            &reconciled,
            self.id,
            name,
            args,
        );
        Ok(hit.then(|| crate::words::UNRESOLVED_REFUSED.to_owned()))
    }
}

/// Whether an earlier turn (not `turn`) called `name` with `args`, started it, and neither a
/// result nor a human reconciliation was recorded after it started.
pub(crate) fn unresolved_among(
    calls: &[Event],
    started: &[Event],
    finished: &[Event],
    reconciled: &[Event],
    turn: i64,
    name: &str,
    args: &Value,
) -> bool {
    calls.iter().any(|call| {
        let body = body_of(call);
        if call.data.turn_id == Some(turn)
            || body.get("name").and_then(Value::as_str) != Some(name)
            || body.get("args") != Some(args)
        {
            return false;
        }
        let Some(id) = id_of(call) else {
            return false;
        };
        let Some(start) = started
            .iter()
            .filter(|e| e.seq > call.seq && id_of(e).as_deref() == Some(id.as_str()))
            .map(|e| e.seq)
            .min()
        else {
            return false;
        };
        let has_end = finished
            .iter()
            .any(|e| e.seq > start && id_of(e).as_deref() == Some(id.as_str()));
        let has_reconcile = reconciled
            .iter()
            .any(|e| e.seq > start && id_of(e).as_deref() == Some(id.as_str()));
        !has_end && !has_reconcile
    })
}

fn body_of(e: &Event) -> Value {
    serde_json::from_str(&e.data.body).unwrap_or(Value::Null)
}

fn id_of(e: &Event) -> Option<String> {
    body_of(e)
        .get("id")
        .and_then(Value::as_str)
        .map(str::to_owned)
}

#[cfg(test)]
mod tests;
