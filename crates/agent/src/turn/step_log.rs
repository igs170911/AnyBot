//! The steps of one turn's tool calls (S-6): each call's step is worked out before it runs, and a step that ran
//! is kept so that a later check of what it changed can point at it.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

use anybot_core::budget::{BudgetExhausted, BudgetLedger, CallKind, Reservation, ResourceBudget};
use anybot_core::evidence::{Progress, fingerprint, progress};
use anybot_core::op_state::OpState;
use anybot_core::steps::{Intent, Ran, intent};
use anybot_provider::Usage;
use serde_json::{Value, json};

use super::Turn;
use crate::error::Result;

/// The steps a turn has seen: the ones that ran, and the ones still waiting for their result.
#[derive(Default)]
pub(super) struct StepLog {
    ran: Vec<Ran>,
    pending: BTreeMap<String, Intent>,
    /// Fingerprints of the done results so far in the turn (S-7).
    seen: BTreeSet<u64>,
    /// Consecutive `no_progress` tool results (T-7).
    no_progress_streak: u32,
    /// Task-level resource budget ledger (T-3).
    budget: BudgetLedger,
    /// When the first model call in this turn started.
    started: Option<Instant>,
    /// Durable operation state per call id (R-D).
    op_states: BTreeMap<String, OpState>,
}

impl StepLog {
    /// Start a step log with a task-level resource budget (T-3).
    pub(super) fn with_budget(limit: ResourceBudget) -> Self {
        Self {
            budget: BudgetLedger::new(limit),
            ..Self::default()
        }
    }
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
        log.op_states.insert(call_id.to_owned(), OpState::Admitted);
        Ok(shown)
    }

    /// The progress class of a call that ran (S-7, shadow data): whether its result says something this turn has
    /// not, once what changes on every run is taken out.
    pub(super) fn progress_of(&self, call_id: &str, outcome: &str, text: &str) -> Option<Value> {
        let mut log = crate::agent::lock(&self.steps);
        let kind = log.pending.get(call_id)?.kind;
        let new = outcome == "done" && log.seen.insert(fingerprint(text));
        let class = progress(kind, outcome, new);
        if outcome == "unknown" {
            log.op_states.insert(call_id.to_owned(), OpState::Unknown);
        } else {
            log.op_states.insert(call_id.to_owned(), OpState::Observed);
        }
        match class {
            Progress::NoProgress => {
                log.no_progress_streak = log.no_progress_streak.saturating_add(1);
            }
            Progress::Advanced | Progress::Exploring => log.no_progress_streak = 0,
            Progress::Unknown | Progress::Failed => {}
        }
        Some(json!({ "class": class.as_str(), "new": new }))
    }

    /// Consecutive `no_progress` tool results so far in this turn (T-7).
    pub(super) fn no_progress_streak(&self) -> usize {
        crate::agent::lock(&self.steps).no_progress_streak as usize
    }

    /// Reserve budget for one main model call (T-3).
    pub(super) fn reserve_main_call(
        &self,
        est_input: u64,
    ) -> std::result::Result<Reservation, BudgetExhausted> {
        let mut log = crate::agent::lock(&self.steps);
        let started = *log.started.get_or_insert_with(Instant::now);
        let elapsed_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
        log.budget.reserve(CallKind::Main, est_input, 0, elapsed_ms)
    }

    /// Reconcile a main model call reservation with its actual normalized usage (T-3).
    pub(super) fn reconcile_call(&self, r: Reservation, usage: Usage) {
        let mut log = crate::agent::lock(&self.steps);
        log.budget.reconcile(r, usage.input_total(), usage.output);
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

#[cfg(test)]
mod tests {
    use anybot_core::op_state::{RecoveryAction, recovery_action};

    use super::*;

    #[test]
    fn with_budget_enforces_the_configured_call_limit() {
        let mut log = StepLog::with_budget(ResourceBudget {
            main_calls: Some(1),
            ..ResourceBudget::default()
        });
        let r = log.budget.reserve(CallKind::Main, 100, 0, 0).unwrap();
        log.budget.reconcile(r, 80, 20);
        assert_eq!(
            log.budget.reserve(CallKind::Main, 100, 0, 10),
            Err(BudgetExhausted::MainCalls)
        );
    }

    // INV-budget-2
    #[test]
    fn main_and_aux_calls_share_one_token_budget_ceiling() {
        let mut log = StepLog::with_budget(ResourceBudget {
            main_calls: Some(5),
            aux_calls: Some(5),
            total_input: Some(150),
            total_output: Some(100),
            wall_ms: None,
        });
        let r1 = log.budget.reserve(CallKind::Main, 100, 0, 0).unwrap();
        log.budget.reconcile(r1, 100, 10);
        assert_eq!(
            log.budget.reserve(CallKind::Aux, 60, 0, 10),
            Err(BudgetExhausted::TotalInput)
        );
        let r2 = log.budget.reserve(CallKind::Aux, 50, 0, 10).unwrap();
        log.budget.reconcile(r2, 40, 10);
        assert_eq!(log.budget.used().total_input, 140);
    }

    // INV-op-2
    #[test]
    fn unknown_op_state_requires_reconcile_and_observed_is_already_done() {
        let mut log = StepLog::default();
        log.op_states.insert("c1".into(), OpState::Admitted);
        assert_eq!(
            recovery_action(log.op_states["c1"], true),
            RecoveryAction::SafeToDispatch
        );
        log.op_states.insert("c1".into(), OpState::Unknown);
        assert_eq!(
            recovery_action(log.op_states["c1"], true),
            RecoveryAction::ReconcileOrAskHuman
        );
        log.op_states.insert("c1".into(), OpState::Observed);
        assert_eq!(
            recovery_action(log.op_states["c1"], true),
            RecoveryAction::AlreadyDone
        );
    }
}
