//! Property and state tests for learning eligibility (INV-evo-2).

use proptest::prelude::*;

use super::*;

// INV-evo-2
proptest! {
    #[test]
    fn unverified_partial_blocked_or_failed_turns_never_trigger_learning(
        acted in 0usize..50,
        min_steps in 1usize..10,
        saved in any::<bool>(),
        last_turn_acted in any::<bool>(),
        status_idx in 0u8..5,
    ) {
        let status = match status_idx {
            0 => TaskAssessment::Unverified,
            1 => TaskAssessment::Partial,
            2 => TaskAssessment::Blocked,
            3 => TaskAssessment::Failed,
            _ => TaskAssessment::Pending,
        };
        let got = learn_eligibility(
            Some("done"),
            Some(status),
            acted,
            min_steps,
            saved,
            last_turn_acted,
        );
        prop_assert_ne!(got, LearnEligibility::Learn);
    }
}

// INV-evo-2
#[test]
fn verified_done_turn_with_enough_steps_is_eligible_to_learn() {
    assert_eq!(
        learn_eligibility(
            Some("done"),
            Some(TaskAssessment::Verified),
            5,
            5,
            false,
            true
        ),
        LearnEligibility::Learn
    );
    assert_eq!(
        learn_eligibility(Some("done"), None, 5, 5, false, true),
        LearnEligibility::Learn
    );
    assert_eq!(
        learn_eligibility(
            Some("done"),
            Some(TaskAssessment::Unverified),
            10,
            5,
            false,
            true
        ),
        LearnEligibility::Wait
    );
    assert_eq!(
        learn_eligibility(
            Some("done"),
            Some(TaskAssessment::Failed),
            10,
            5,
            false,
            true
        ),
        LearnEligibility::Drop
    );
}
