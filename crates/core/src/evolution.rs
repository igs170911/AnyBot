//! When a finished stretch of conversation may turn into a skill (INV-evo-2): pure logic, no IO.

use crate::rules::TaskAssessment;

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
