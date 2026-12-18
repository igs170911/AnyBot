//! Property and state tests for evolution promotion guardrails and learning eligibility
//! (INV-evo-1, INV-evo-2).

use proptest::prelude::*;

use super::*;

fn base_req() -> PromotionRequest {
    PromotionRequest {
        kind: ProposalKind::Skill,
        rule_tier: None,
        expected_baseline: 3,
        current_baseline: 3,
        verdict: EvalVerdict::Verified,
        critical_regressions: 0,
        evidence_count: 5,
        min_evidence: 3,
    }
}

// INV-evo-1
#[test]
fn missing_or_immature_delayed_evidence_is_never_zero_filled() {
    assert_eq!(
        evaluate_window(&ObservationWindow {
            elapsed_ms: 500,
            required_ms: 1000,
            baseline_metric: Some(1.0),
            observed_metric: Some(10.0),
            min_delta: 0.1,
        }),
        EvalVerdict::Inconclusive
    );
    assert_eq!(
        evaluate_window(&ObservationWindow {
            elapsed_ms: 2000,
            required_ms: 1000,
            baseline_metric: Some(1.0),
            observed_metric: None,
            min_delta: 0.1,
        }),
        EvalVerdict::Inconclusive
    );
    assert_eq!(
        evaluate_window(&ObservationWindow {
            elapsed_ms: 2000,
            required_ms: 1000,
            baseline_metric: Some(1.0),
            observed_metric: Some(1.5),
            min_delta: 0.2,
        }),
        EvalVerdict::Verified
    );
    assert_eq!(
        evaluate_window(&ObservationWindow {
            elapsed_ms: 2000,
            required_ms: 1000,
            baseline_metric: Some(1.0),
            observed_metric: Some(0.9),
            min_delta: 0.0,
        }),
        EvalVerdict::Rejected
    );
}

// INV-evo-1
proptest! {
    #[test]
    fn hard_rules_stale_baselines_and_regressions_never_promote(
        expected in 0u64..100,
        current in 0u64..100,
        regressions in 0usize..10,
        evidence in 0usize..20,
        min_ev in 0usize..10,
        is_hard in any::<bool>(),
        verdict_idx in 0u8..3,
    ) {
        let verdict = match verdict_idx {
            0 => EvalVerdict::Verified,
            1 => EvalVerdict::Rejected,
            _ => EvalVerdict::Inconclusive,
        };
        let req = PromotionRequest {
            kind: ProposalKind::Rule,
            rule_tier: Some(if is_hard { RuleTier::Hard } else { RuleTier::Soft }),
            expected_baseline: expected,
            current_baseline: current,
            verdict,
            critical_regressions: regressions,
            evidence_count: evidence,
            min_evidence: min_ev,
        };
        let got = decide_promotion(&req);
        if is_hard {
            prop_assert_eq!(got, PromotionDecision::Reject(RejectReason::HardRuleProtected));
        } else if expected != current {
            prop_assert_eq!(got, PromotionDecision::Reject(RejectReason::BaselineMismatch));
        } else if regressions > 0 {
            prop_assert_eq!(got, PromotionDecision::Reject(RejectReason::CriticalRegression));
        } else if verdict == EvalVerdict::Rejected {
            prop_assert_eq!(got, PromotionDecision::Reject(RejectReason::EvaluationRejected));
        } else if verdict == EvalVerdict::Inconclusive {
            prop_assert_eq!(got, PromotionDecision::Hold(HoldReason::InconclusiveEvidence));
        } else if evidence < min_ev.max(1) {
            prop_assert_eq!(got, PromotionDecision::Hold(HoldReason::InsufficientEvidence));
        } else {
            prop_assert_eq!(got, PromotionDecision::Promote);
        }
    }
}

// INV-evo-1
#[test]
fn verified_candidate_clearing_all_guards_promotes() {
    assert_eq!(decide_promotion(&base_req()), PromotionDecision::Promote);
}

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
