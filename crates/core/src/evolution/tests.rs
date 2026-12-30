//! Property and unit tests for learning eligibility, repair mode, and skill outcome
//! classification (`INV-evo-2`, `INV-evo-3`).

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
        used_skill in any::<bool>(),
        had_recovery in any::<bool>(),
        status_idx in 0u8..5,
    ) {
        let status = match status_idx {
            0 => TaskAssessment::Unverified,
            1 => TaskAssessment::Partial,
            2 => TaskAssessment::Blocked,
            3 => TaskAssessment::Failed,
            _ => TaskAssessment::Pending,
        };
        let got = evaluate_learning(&LearnSignals {
            end_reason: Some("done"),
            assessment: Some(status),
            acted,
            min_steps,
            repair_min_steps: 1,
            saved,
            last_turn_acted,
            used_skill,
            had_recovery,
        });
        prop_assert_ne!(got, LearnEligibility::Learn);
    }

    // INV-evo-3
    #[test]
    fn skill_outcome_classification_never_marks_failed_or_unverified_as_ok(
        reason in prop_oneof![
            Just("done"),
            Just("failed"),
            Just("stopped"),
            Just("interrupted"),
        ],
        assessment_idx in 0u8..7,
    ) {
        let assessment = match assessment_idx {
            0 => None,
            1 => Some(TaskAssessment::Verified),
            2 => Some(TaskAssessment::NotApplicable),
            3 => Some(TaskAssessment::Partial),
            4 => Some(TaskAssessment::Unverified),
            5 => Some(TaskAssessment::Blocked),
            _ => Some(TaskAssessment::Failed),
        };
        let raw = skill_outcome_of(reason, assessment);
        let kind = classify_skill_outcome(raw);
        if matches!(reason, "stopped" | "interrupted") {
            prop_assert_eq!(kind, SkillOutcomeKind::Stopped);
        } else if reason == "failed"
            || matches!(
                assessment,
                Some(
                    TaskAssessment::Partial
                        | TaskAssessment::Unverified
                        | TaskAssessment::Blocked
                        | TaskAssessment::Failed
                )
            )
        {
            prop_assert_eq!(kind, SkillOutcomeKind::Failed);
        } else {
            prop_assert_eq!(kind, SkillOutcomeKind::Ok);
        }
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

// INV-evo-3
#[test]
fn repair_mode_lowers_step_threshold_only_when_skill_used_and_recovered() {
    let base = LearnSignals {
        end_reason: Some("done"),
        assessment: Some(TaskAssessment::Verified),
        acted: 2,
        min_steps: 5,
        repair_min_steps: 1,
        saved: false,
        last_turn_acted: true,
        used_skill: true,
        had_recovery: true,
    };
    assert_eq!(evaluate_learning(&base), LearnEligibility::Learn);
    assert_eq!(
        evaluate_learning(&LearnSignals {
            had_recovery: false,
            ..base
        }),
        LearnEligibility::Wait
    );
    assert_eq!(
        evaluate_learning(&LearnSignals {
            used_skill: false,
            ..base
        }),
        LearnEligibility::Wait
    );
    assert_eq!(
        evaluate_learning(&LearnSignals { acted: 0, ..base }),
        LearnEligibility::Wait
    );
    assert!(!skill_needs_attention(2));
    assert!(skill_needs_attention(3));
}
