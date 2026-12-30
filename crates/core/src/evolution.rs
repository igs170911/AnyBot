//! Deterministic skill learning eligibility, repair triggers, and skill outcome
//! classification (`INV-evo-2`, `INV-evo-3`): pure logic, no IO.

use crate::rules::TaskAssessment;

/// Whether a finished conversation stretch is eligible to trigger automatic skill learning.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LearnEligibility {
    Learn,
    Wait,
    Drop,
}

/// Inputs describing a conversation stretch when deciding whether to learn or repair a skill.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LearnSignals<'a> {
    /// How the last turn ended (`done`, `stopped`, `failed`, `interrupted`).
    pub end_reason: Option<&'a str>,
    /// Deterministic task assessment from the last `turn.ended` event, when present.
    pub assessment: Option<TaskAssessment>,
    /// Number of successful acting tool steps in the stretch.
    pub acted: usize,
    /// Step threshold for learning a brand-new skill from scratch.
    pub min_steps: usize,
    /// Lower step threshold when repairing an already-used skill after failure or correction.
    pub repair_min_steps: usize,
    /// Whether the Bot already offered a skill explicitly via `save_skill`.
    pub saved: bool,
    /// Whether the last turn ran an acting tool.
    pub last_turn_acted: bool,
    /// Whether an existing skill was loaded via `use_skill` during the stretch.
    pub used_skill: bool,
    /// Whether the stretch recovered from a tool failure/denial or multi-turn user correction.
    pub had_recovery: bool,
}

/// Evidence-gated eligibility for automatic skill learning and post-failure repair
/// (`INV-evo-2`, `INV-evo-3`): unverified, partial, blocked, pending, or failed task
/// assessments never trigger `Learn`. When an existing skill was used and the stretch
/// recovered from a failure or correction before finishing cleanly, `repair_min_steps`
/// suffices.
#[must_use]
pub fn evaluate_learning(s: &LearnSignals<'_>) -> LearnEligibility {
    if s.saved {
        return LearnEligibility::Drop;
    }
    match s.assessment {
        Some(TaskAssessment::Failed) => return LearnEligibility::Drop,
        Some(
            TaskAssessment::Unverified
            | TaskAssessment::Partial
            | TaskAssessment::Blocked
            | TaskAssessment::Pending,
        ) => {
            return if s.last_turn_acted {
                LearnEligibility::Wait
            } else {
                LearnEligibility::Drop
            };
        }
        Some(TaskAssessment::Verified | TaskAssessment::NotApplicable) | None => {}
    }
    let threshold = if s.used_skill && s.had_recovery {
        s.repair_min_steps.min(s.min_steps)
    } else {
        s.min_steps
    };
    match s.end_reason {
        Some("done") if s.acted >= threshold => LearnEligibility::Learn,
        Some("done") if !s.last_turn_acted => LearnEligibility::Drop,
        _ => LearnEligibility::Wait,
    }
}

/// Evidence-gated eligibility for automatic skill learning (`INV-evo-2`):
/// convenience wrapper without repair signals.
#[must_use]
pub fn learn_eligibility(
    end_reason: Option<&str>,
    assessment: Option<TaskAssessment>,
    acted: usize,
    min_steps: usize,
    saved: bool,
    last_turn_acted: bool,
) -> LearnEligibility {
    evaluate_learning(&LearnSignals {
        end_reason,
        assessment,
        acted,
        min_steps,
        repair_min_steps: min_steps,
        saved,
        last_turn_acted,
        used_skill: false,
        had_recovery: false,
    })
}

/// Coarse quality bucket for a settled `skill_uses.outcome` value (`INV-evo-3`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkillOutcomeKind {
    Ok,
    Failed,
    Stopped,
}

/// Deterministic `skill_uses.outcome` string derived from `turn.ended` `reason` and
/// `TaskAssessment` (`INV-evo-3`).
#[must_use]
pub fn skill_outcome_of(end_reason: &str, assessment: Option<TaskAssessment>) -> &'static str {
    match end_reason {
        "stopped" => return "stopped",
        "interrupted" => return "interrupted",
        "failed" => return "failed",
        _ => {}
    }
    match assessment {
        Some(TaskAssessment::Verified) => "verified",
        Some(TaskAssessment::Partial) => "partial",
        Some(TaskAssessment::Unverified) => "unverified",
        Some(TaskAssessment::Blocked) => "blocked",
        Some(TaskAssessment::Failed) => "failed",
        Some(TaskAssessment::Pending | TaskAssessment::NotApplicable) | None => {
            if end_reason == "done" {
                "done"
            } else {
                "failed"
            }
        }
    }
}

/// Classify a stored `skill_uses.outcome` string into `Ok`, `Failed`, or `Stopped` (`INV-evo-3`).
#[must_use]
pub fn classify_skill_outcome(outcome: &str) -> SkillOutcomeKind {
    match outcome {
        "verified" | "done" => SkillOutcomeKind::Ok,
        "stopped" | "interrupted" => SkillOutcomeKind::Stopped,
        _ => SkillOutcomeKind::Failed,
    }
}

/// Whether a skill's current version has reached the consecutive-failure warning threshold.
#[must_use]
pub fn skill_needs_attention(fail_streak: i64) -> bool {
    let limit = i64::try_from(crate::limits::SKILL_FAIL_WARN_STREAK).unwrap_or(i64::MAX);
    fail_streak >= limit
}

#[cfg(test)]
mod tests;
