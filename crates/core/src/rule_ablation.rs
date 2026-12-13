//! Rule ablation and subtraction policy (M6 R-9 / Slice G).
//!
//! Hard safety/permission/verification invariants can never be disabled by
//! curation or ablation; soft rules require zero critical regressions and a
//! minimum sample size before becoming reviewable removal candidates.

mod replay;

pub use replay::{ReplayCase, ReplayPlan, ReplayReport, replay_ablation};

/// Governance tier of a rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuleTier {
    /// Security, permission, verification integrity, secret/ACL guards.
    Hard,
    /// Style, conciseness, general strategy heuristics.
    Soft,
    /// Metrics/telemetry only.
    Observe,
}

/// Offline A/B replay evidence comparing baseline (with rule) vs variant (without rule).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AblationEvidence {
    pub rule_id: u64,
    pub tier: RuleTier,
    pub sample_size: u32,
    pub critical_regressions: u32,
    pub verified_baseline: u32,
    pub verified_without_rule: u32,
}

/// Outcome of evaluating whether a rule may be proposed for removal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AblationVerdict {
    /// Safe to propose for human review and versioned removal (never auto-published).
    RemovalCandidate,
    /// Keep the rule: either insufficient samples or verified success regressed.
    Keep,
}

/// Why an ablation request was rejected outright.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum AblationError {
    #[error("hard invariant rules cannot be disabled or ablated")]
    HardRuleProtected,
}

/// Minimum offline replay sample size before a soft rule can be proposed for removal.
pub const MIN_ABLATION_SAMPLES: u32 = 10;

/// Evaluate offline ablation evidence for a rule (INV-ablation-1).
pub const fn evaluate_ablation(ev: AblationEvidence) -> Result<AblationVerdict, AblationError> {
    if matches!(ev.tier, RuleTier::Hard) {
        return Err(AblationError::HardRuleProtected);
    }
    if ev.sample_size < MIN_ABLATION_SAMPLES
        || ev.critical_regressions > 0
        || ev.verified_without_rule < ev.verified_baseline
    {
        return Ok(AblationVerdict::Keep);
    }
    Ok(AblationVerdict::RemovalCandidate)
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    // INV-ablation-1
    proptest! {
        #[test]
        fn hard_rules_are_never_eligible_for_ablation_or_removal(
            rule_id in 1u64..1000,
            sample_size in 0u32..500,
            verified_baseline in 0u32..500,
            verified_without_rule in 0u32..500,
        ) {
            let ev = AblationEvidence {
                rule_id,
                tier: RuleTier::Hard,
                sample_size,
                critical_regressions: 0,
                verified_baseline,
                verified_without_rule,
            };
            prop_assert_eq!(evaluate_ablation(ev), Err(AblationError::HardRuleProtected));
        }

        #[test]
        fn soft_rule_with_any_critical_regression_is_always_kept(
            regressions in 1u32..100,
            sample_size in MIN_ABLATION_SAMPLES..500,
        ) {
            let ev = AblationEvidence {
                rule_id: 42,
                tier: RuleTier::Soft,
                sample_size,
                critical_regressions: regressions,
                verified_baseline: 50,
                verified_without_rule: 50,
            };
            prop_assert_eq!(evaluate_ablation(ev), Ok(AblationVerdict::Keep));
        }
    }

    #[test]
    fn clean_soft_rule_with_enough_samples_becomes_removal_candidate() {
        let ev = AblationEvidence {
            rule_id: 7,
            tier: RuleTier::Soft,
            sample_size: MIN_ABLATION_SAMPLES,
            critical_regressions: 0,
            verified_baseline: 10,
            verified_without_rule: 10,
        };
        assert_eq!(evaluate_ablation(ev), Ok(AblationVerdict::RemovalCandidate));
    }
}
