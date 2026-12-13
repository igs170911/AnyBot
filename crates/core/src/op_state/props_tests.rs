//! Property tests for crash-recovery operation state rules (INV-op-1).

use proptest::prelude::*;

use super::{OpState, RecoveryAction, recovery_action};

fn any_state() -> impl Strategy<Value = OpState> {
    prop_oneof![
        Just(OpState::Requested),
        Just(OpState::Admitted),
        Just(OpState::Started),
        Just(OpState::Observed),
        Just(OpState::Unknown),
        Just(OpState::Reconciled),
    ]
}

proptest! {
    // INV-op-1
    #[test]
    fn started_or_unknown_never_auto_dispatches_and_terminal_is_always_done(
        state in any_state(),
        ok in any::<bool>(),
    ) {
        let act = recovery_action(state, ok);
        match state {
            OpState::Started | OpState::Unknown => {
                prop_assert_eq!(act, RecoveryAction::ReconcileOrAskHuman);
            }
            OpState::Observed | OpState::Reconciled => {
                prop_assert_eq!(act, RecoveryAction::AlreadyDone);
            }
            OpState::Requested | OpState::Admitted => {
                if ok {
                    prop_assert_eq!(act, RecoveryAction::SafeToDispatch);
                } else {
                    prop_assert_eq!(act, RecoveryAction::ReconcileOrAskHuman);
                }
            }
        }
    }
}
