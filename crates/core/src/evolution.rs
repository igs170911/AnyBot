//! Domain-agnostic evolution & learning promotion guardrails (Spec §4–§6, INV-evo-1, INV-evo-2).
//!
//! Keeps deterministic evaluation verdicts, delayed-evidence window handling, optimistic-CAS
//! promotion checks, and evidence-gated learning eligibility in `anybot-core` (pure logic, no IO).

use crate::rule_ablation::RuleTier;
use crate::rules::TaskAssessment;

/// Kind of versioned artifact proposed by the evolution loop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProposalKind {
    Skill,
    Strategy,
    Rule,
}

/// Three-valued evaluation outcome; missing or immature data stays `Inconclusive`, never zero-filled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvalVerdict {
    Verified,
    Rejected,
    Inconclusive,
}

/// Inputs to judge a delayed-outcome observation window without faking missing metrics as zero.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ObservationWindow {
    pub elapsed_ms: u64,
    pub required_ms: u64,
    pub baseline_metric: Option<f64>,
    pub observed_metric: Option<f64>,
    /// Minimum relative or absolute improvement required (`observed - baseline >= min_delta`).
    pub min_delta: f64,
}

/// Evaluate a delayed-outcome window: immature windows or missing metrics are always `Inconclusive`.
#[must_use]
pub fn evaluate_window(w: &ObservationWindow) -> EvalVerdict {
    if w.elapsed_ms < w.required_ms {
        return EvalVerdict::Inconclusive;
    }
    let (Some(base), Some(obs)) = (w.baseline_metric, w.observed_metric) else {
        return EvalVerdict::Inconclusive;
    };
    if !base.is_finite() || !obs.is_finite() || !w.min_delta.is_finite() {
        return EvalVerdict::Inconclusive;
    }
    if obs - base >= w.min_delta {
        EvalVerdict::Verified
    } else {
        EvalVerdict::Rejected
    }
}

/// Why a candidate cannot be promoted right now, even though it was not permanently rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoldReason {
    InconclusiveEvidence,
    InsufficientEvidence,
}

/// Why a candidate is permanently rejected by deterministic guardrails.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RejectReason {
    HardRuleProtected,
    BaselineMismatch,
    CriticalRegression,
    EvaluationRejected,
}

/// Deterministic decision of the evolution promotion gate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromotionDecision {
    Promote,
    Hold(HoldReason),
    Reject(RejectReason),
}

/// Inputs to the evolution promotion gate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PromotionRequest {
    pub kind: ProposalKind,
    /// Present when the proposal modifies or disables a rule.
    pub rule_tier: Option<RuleTier>,
    /// Baseline version the proposal was derived from (CAS guard).
    pub expected_baseline: u64,
    /// Active version currently in store.
    pub current_baseline: u64,
    pub verdict: EvalVerdict,
    pub critical_regressions: usize,
    pub evidence_count: usize,
    pub min_evidence: usize,
}

/// Deterministic promotion gate (INV-evo-1): hard rules, stale CAS baselines, critical regressions
/// and rejected evaluations are always rejected; inconclusive or thin evidence is held; only
/// verified proposals clearing every guard may promote.
#[must_use]
pub fn decide_promotion(req: &PromotionRequest) -> PromotionDecision {
    if req.rule_tier == Some(RuleTier::Hard) {
        return PromotionDecision::Reject(RejectReason::HardRuleProtected);
    }
    if req.expected_baseline != req.current_baseline {
        return PromotionDecision::Reject(RejectReason::BaselineMismatch);
    }
    if req.critical_regressions > 0 {
        return PromotionDecision::Reject(RejectReason::CriticalRegression);
    }
    match req.verdict {
        EvalVerdict::Rejected => {
            return PromotionDecision::Reject(RejectReason::EvaluationRejected);
        }
        EvalVerdict::Inconclusive => {
            return PromotionDecision::Hold(HoldReason::InconclusiveEvidence);
        }
        EvalVerdict::Verified => {}
    }
    if req.evidence_count < req.min_evidence.max(1) {
        return PromotionDecision::Hold(HoldReason::InsufficientEvidence);
    }
    PromotionDecision::Promote
}

/// Whether a finished conversation stretch is eligible to trigger automatic skill learning.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LearnEligibility {
    Learn,
    Wait,
    Drop,
}

/// Evidence-gated eligibility for automatic skill learning (INV-evo-2):
/// unverified, partial, blocked or failed task assessments never trigger `Learn`.
#[must_use]
pub fn learn_eligibility(
    end_reason: Option<&str>,
    assessment: Option<TaskAssessment>,
    acted: usize,
    min_steps: usize,
    saved: bool,
    last_turn_acted: bool,
) -> LearnEligibility {
    if saved {
        return LearnEligibility::Drop;
    }
    match assessment {
        Some(TaskAssessment::Failed) => return LearnEligibility::Drop,
        Some(
            TaskAssessment::Unverified
            | TaskAssessment::Partial
            | TaskAssessment::Blocked
            | TaskAssessment::Pending,
        ) => {
            return if last_turn_acted {
                LearnEligibility::Wait
            } else {
                LearnEligibility::Drop
            };
        }
        Some(TaskAssessment::Verified | TaskAssessment::NotApplicable) | None => {}
    }
    match end_reason {
        Some("done") if acted >= min_steps => LearnEligibility::Learn,
        Some("done") if !last_turn_acted => LearnEligibility::Drop,
        _ => LearnEligibility::Wait,
    }
}

#[cfg(test)]
mod tests;
