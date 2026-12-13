//! The steps of one turn's tool calls (S-6): each call's step is worked out before it runs, and a step that ran
//! is kept so that a later check of what it changed can point at it.

use std::collections::BTreeMap;

use anybot_core::steps::{Intent, Ran, intent};
use serde_json::Value;

use super::Turn;
use crate::error::Result;

/// The steps a turn has seen: the ones that ran, and the ones still waiting for their result.
#[derive(Default)]
pub(super) struct StepLog {
    ran: Vec<Ran>,
    pending: BTreeMap<String, Intent>,
}

impl Turn<'_> {
    /// The step of a call about to run, from the steps that ran before it (INV-step-3). It is kept until the
    /// call ends.
    pub(super) async fn plan_step(&self, call_id: &str, name: &str, args: &Value) -> Result<Value> {
        let notes = self
            .agent
            .work_notes(self.thread.id)
            .await?
            .unwrap_or_default();
        let criteria = crate::goal::notes::sheet(&notes).criteria.len();
        let mut log = crate::agent::lock(&self.steps);
        let step = intent(name, args, criteria, &log.ran);
        let shown = step.to_json(call_id);
        log.pending.insert(call_id.to_owned(), step);
        Ok(shown)
    }

    /// A call has ended. `ended_at` is the event that ended it when the call ran; a call that never ran (refused,
    /// cancelled) builds nothing and leaves no step behind.
    pub(super) fn end_step(&self, call_id: &str, ended_at: Option<u64>) {
        let mut log = crate::agent::lock(&self.steps);
        let Some(step) = log.pending.remove(call_id) else {
            return;
        };
        if ended_at.is_some() {
            log.ran.push(Ran {
                id: call_id.to_owned(),
                kind: step.kind,
                target: step.target,
                ended_at,
            });
        }
    }
}
