//! Durable operation lifecycle and crash-recovery rules (R-D):
//! never blind-retry an operation that may already have executed.

/// Durable state of one side-effecting tool operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpState {
    /// Model requested the call; not yet admitted by gate.
    Requested,
    /// Admitted by gate; not yet dispatched to the tool/remote.
    Admitted,
    /// Dispatched (`tool.started` recorded); outcome not yet observed.
    Started,
    /// Terminal outcome recorded (`tool.finished`).
    Observed,
    /// Dispatched, crashed or disconnected before outcome was observed.
    Unknown,
    /// Unknown outcome was reconciled against external state or receipt.
    Reconciled,
}

/// What crash recovery may do for an operation in a given [`OpState`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoveryAction {
    /// Proven not yet dispatched: may run if authorization and budget still hold.
    SafeToDispatch,
    /// May already have executed: must reconcile external state or ask the user.
    ReconcileOrAskHuman,
    /// Terminal outcome already recorded: idempotent no-op.
    AlreadyDone,
}

/// Decide the crash-recovery action for an operation (INV-op-1).
#[must_use]
pub const fn recovery_action(state: OpState, authorized_and_within_budget: bool) -> RecoveryAction {
    match state {
        OpState::Requested | OpState::Admitted => {
            if authorized_and_within_budget {
                RecoveryAction::SafeToDispatch
            } else {
                RecoveryAction::ReconcileOrAskHuman
            }
        }
        OpState::Started | OpState::Unknown => RecoveryAction::ReconcileOrAskHuman,
        OpState::Observed | OpState::Reconciled => RecoveryAction::AlreadyDone,
    }
}

#[cfg(test)]
mod props_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recovery_never_blind_retries_started_or_unknown_and_skips_terminal() {
        assert_eq!(
            recovery_action(OpState::Admitted, true),
            RecoveryAction::SafeToDispatch
        );
        assert_eq!(
            recovery_action(OpState::Admitted, false),
            RecoveryAction::ReconcileOrAskHuman
        );
        assert_eq!(
            recovery_action(OpState::Started, true),
            RecoveryAction::ReconcileOrAskHuman
        );
        assert_eq!(
            recovery_action(OpState::Unknown, true),
            RecoveryAction::ReconcileOrAskHuman
        );
        assert_eq!(
            recovery_action(OpState::Observed, true),
            RecoveryAction::AlreadyDone
        );
        assert_eq!(
            recovery_action(OpState::Reconciled, false),
            RecoveryAction::AlreadyDone
        );
    }
}
