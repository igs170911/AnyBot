//! Dual-status model (turn lifecycle vs task assessment) and deterministic completion gate
//! (Master Plan M1 R-B, INV-rule-3).

use super::ledger::Ledger;

/// Whether the task's outcome was verified, separate from whether the chat turn ended normally.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskAssessment {
    /// Plain chat or simple query with no side effects and no goal contract.
    NotApplicable,
    /// Work is still in progress.
    Pending,
    /// All required effects/goals were verified by deterministic evidence.
    Verified,
    /// Side effects or a goal remain without required verification evidence.
    Unverified,
    /// Turn was stopped or cut short with work in progress.
    Partial,
    /// Blocked on missing authorization, budget, or external reconciliation.
    Blocked,
    /// Turn ended in failure.
    Failed,
}

impl TaskAssessment {
    /// Wire name stored in `turn.ended` events.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NotApplicable => "not_applicable",
            Self::Pending => "pending",
            Self::Verified => "verified",
            Self::Unverified => "unverified",
            Self::Partial => "partial",
            Self::Blocked => "blocked",
            Self::Failed => "failed",
        }
    }

    /// Parse a wire name from a `turn.ended` event.
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "not_applicable" => Some(Self::NotApplicable),
            "pending" => Some(Self::Pending),
            "verified" => Some(Self::Verified),
            "unverified" => Some(Self::Unverified),
            "partial" => Some(Self::Partial),
            "blocked" => Some(Self::Blocked),
            "failed" => Some(Self::Failed),
            _ => None,
        }
    }
}

/// Deterministic completion gate (INV-rule-3):
/// - `failed` -> `Failed`
/// - `stopped` -> `Partial` when effects or a goal exist, else `NotApplicable`
/// - `done` -> `Unverified` whenever `ledger.open` is non-empty (even if a model verifier said
///   `goal_verified == true`), or when `has_goal && !goal_verified`; `NotApplicable` when there
///   are no effects and no goal; `Verified` only when work happened and all required evidence cleared.
#[must_use]
pub fn assess_turn(
    end_reason: &str,
    ledger: &Ledger,
    has_goal: bool,
    goal_verified: bool,
) -> TaskAssessment {
    match end_reason {
        "failed" => TaskAssessment::Failed,
        "stopped" => {
            if has_goal || !ledger.effects.is_empty() {
                TaskAssessment::Partial
            } else {
                TaskAssessment::NotApplicable
            }
        }
        "done" => {
            if !ledger.open.is_empty() || (has_goal && !goal_verified) {
                TaskAssessment::Unverified
            } else if ledger.effects.is_empty() && !has_goal {
                TaskAssessment::NotApplicable
            } else {
                TaskAssessment::Verified
            }
        }
        _ => TaskAssessment::Blocked,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::Run;

    fn run(name: &str, path: &str, seq: u64) -> Run {
        Run {
            name: name.to_owned(),
            action: None,
            ok: true,
            pictured: false,
            path: Some(path.to_owned()),
            command: None,
            seq: Some(seq),
            call_id: Some(format!("c{seq}")),
            machine: None,
            truncated: false,
            unseen: false,
            no_effect: false,
            hash: None,
        }
    }

    // INV-rule-3
    #[test]
    fn plain_chat_is_not_applicable_and_never_fakes_verified() {
        let empty = Ledger::from_runs(&[]);
        assert_eq!(
            assess_turn("done", &empty, false, false),
            TaskAssessment::NotApplicable
        );
        assert_eq!(
            assess_turn("stopped", &empty, false, false),
            TaskAssessment::NotApplicable
        );
    }

    // INV-rule-3
    #[test]
    fn open_effects_prevent_verified_even_when_goal_verifier_passed() {
        let ledger = Ledger::from_runs(&[run("edit_file", "a.txt", 1)]);
        assert_eq!(
            assess_turn("done", &ledger, true, true),
            TaskAssessment::Unverified
        );
    }

    // INV-rule-3
    #[test]
    fn unverified_goal_without_open_effects_is_still_unverified() {
        let empty = Ledger::from_runs(&[]);
        assert_eq!(
            assess_turn("done", &empty, true, false),
            TaskAssessment::Unverified
        );
    }

    // INV-rule-3
    #[test]
    fn cleared_effects_and_verified_goal_produce_verified() {
        let ledger =
            Ledger::from_runs(&[run("edit_file", "a.txt", 1), run("read_file", "a.txt", 2)]);
        assert_eq!(
            assess_turn("done", &ledger, false, false),
            TaskAssessment::Verified
        );
        assert_eq!(
            assess_turn("done", &ledger, true, true),
            TaskAssessment::Verified
        );
    }

    // INV-rule-3
    #[test]
    fn stopped_with_work_is_partial_and_failed_is_failed() {
        let ledger = Ledger::from_runs(&[run("edit_file", "a.txt", 1)]);
        assert_eq!(
            assess_turn("stopped", &ledger, false, false),
            TaskAssessment::Partial
        );
        assert_eq!(
            assess_turn("failed", &ledger, false, false),
            TaskAssessment::Failed
        );
    }

    // INV-rule-3
    #[test]
    fn wire_names_round_trip() {
        for status in [
            TaskAssessment::NotApplicable,
            TaskAssessment::Pending,
            TaskAssessment::Verified,
            TaskAssessment::Unverified,
            TaskAssessment::Partial,
            TaskAssessment::Blocked,
            TaskAssessment::Failed,
        ] {
            assert_eq!(TaskAssessment::parse(status.as_str()), Some(status));
        }
        assert_eq!(TaskAssessment::parse("unknown"), None);
    }
}
