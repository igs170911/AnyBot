//! Deterministic offline A/B replay for rule ablation (M6 R-9, INV-ablation-3).
//! Replays sanitized fixed fixtures without executing external side effects or calling paid models.

use super::{AblationError, AblationEvidence, AblationVerdict, RuleTier, evaluate_ablation};

/// One sanitized offline fixture comparing baseline A (with rule) vs variant B (without rule).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplayCase {
    pub case_id: String,
    pub baseline_verified: bool,
    pub variant_verified: bool,
    pub critical_regression: bool,
    pub baseline_tokens: u64,
    pub variant_tokens: u64,
    pub holdout: bool,
}

/// Offline A/B replay request for a single rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplayPlan {
    pub rule_id: u64,
    pub tier: RuleTier,
    pub cases: Vec<ReplayCase>,
}

/// Deterministic summary produced by [`replay_ablation`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplayReport {
    pub rule_id: u64,
    pub sample_size: u32,
    pub holdout_size: u32,
    pub critical_regressions: u32,
    pub verified_baseline: u32,
    pub verified_without_rule: u32,
    pub token_delta: i64,
    pub verdict: AblationVerdict,
    pub requires_review: bool,
}

/// Deterministically replay baseline A vs variant B on fixed fixtures (INV-ablation-3).
pub fn replay_ablation(plan: &ReplayPlan) -> Result<ReplayReport, AblationError> {
    if matches!(plan.tier, RuleTier::Hard) {
        return Err(AblationError::HardRuleProtected);
    }
    let sample_size = u32::try_from(plan.cases.len()).unwrap_or(u32::MAX);
    let mut holdout_size = 0u32;
    let mut critical_regressions = 0u32;
    let mut verified_baseline = 0u32;
    let mut verified_without_rule = 0u32;
    let mut baseline_tokens = 0u64;
    let mut variant_tokens = 0u64;

    for case in &plan.cases {
        if case.holdout {
            holdout_size = holdout_size.saturating_add(1);
        }
        if case.baseline_verified {
            verified_baseline = verified_baseline.saturating_add(1);
        }
        if case.variant_verified {
            verified_without_rule = verified_without_rule.saturating_add(1);
        }
        let regressed_verified = case.baseline_verified && !case.variant_verified;
        if case.critical_regression || regressed_verified {
            critical_regressions = critical_regressions.saturating_add(1);
        }
        baseline_tokens = baseline_tokens.saturating_add(case.baseline_tokens);
        variant_tokens = variant_tokens.saturating_add(case.variant_tokens);
    }

    let evidence = AblationEvidence {
        rule_id: plan.rule_id,
        tier: plan.tier,
        sample_size,
        critical_regressions,
        verified_baseline,
        verified_without_rule,
    };
    let verdict = evaluate_ablation(evidence)?;
    let token_delta = i64::try_from(variant_tokens).unwrap_or(i64::MAX)
        - i64::try_from(baseline_tokens).unwrap_or(i64::MAX);

    Ok(ReplayReport {
        rule_id: plan.rule_id,
        sample_size,
        holdout_size,
        critical_regressions,
        verified_baseline,
        verified_without_rule,
        token_delta,
        verdict,
        requires_review: true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rule_ablation::MIN_ABLATION_SAMPLES;

    fn ok_cases(n: usize) -> Vec<ReplayCase> {
        (0..n)
            .map(|i| ReplayCase {
                case_id: format!("c-{i}"),
                baseline_verified: true,
                variant_verified: true,
                critical_regression: false,
                baseline_tokens: 400,
                variant_tokens: 340,
                holdout: i % 3 == 0,
            })
            .collect()
    }

    // INV-ablation-3
    #[test]
    fn offline_replay_is_deterministic_protects_hard_rules_and_catches_regressions() {
        let hard = ReplayPlan {
            rule_id: 1,
            tier: RuleTier::Hard,
            cases: ok_cases(MIN_ABLATION_SAMPLES as usize),
        };
        assert_eq!(
            replay_ablation(&hard),
            Err(AblationError::HardRuleProtected)
        );

        let clean = ReplayPlan {
            rule_id: 2,
            tier: RuleTier::Soft,
            cases: ok_cases(MIN_ABLATION_SAMPLES as usize),
        };
        let r1 = replay_ablation(&clean).expect("clean replay");
        let r2 = replay_ablation(&clean).expect("repeatable replay");
        assert_eq!(r1, r2);
        assert_eq!(r1.verdict, AblationVerdict::RemovalCandidate);
        assert!(r1.requires_review);
        assert!(r1.token_delta < 0);

        let mut with_reg = ok_cases(MIN_ABLATION_SAMPLES as usize);
        with_reg[0].variant_verified = false;
        let reg_plan = ReplayPlan {
            rule_id: 3,
            tier: RuleTier::Soft,
            cases: with_reg,
        };
        let reg_report = replay_ablation(&reg_plan).expect("regression replay");
        assert_eq!(reg_report.verdict, AblationVerdict::Keep);
        assert_eq!(reg_report.critical_regressions, 1);
    }
}
