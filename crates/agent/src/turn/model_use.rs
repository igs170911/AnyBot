//! Small things about using a model in a turn: its thinking level, why it is given up on, how events name it,
//! how long a call took.

use std::time::Instant;

use anybot_core::coded;
use anybot_core::limits::{
    TURN_BUDGET_CHECKPOINT_EVERY, TURN_BUDGET_MIN_STEPS, TURN_BUDGET_WARN_PCT,
    TURN_BUDGET_WARN_SECS,
};
use anybot_provider::{ErrorKind, Thinking};
use anybot_store::BotModel;
use serde_json::{Value, json};

use crate::goal::mode::Mode;

pub(super) fn thinking_of(s: &str) -> Thinking {
    match s {
        "fast" => Thinking::Fast,
        "balanced" => Thinking::Balanced,
        "deep" => Thinking::Deep,
        _ => Thinking::Auto,
    }
}

/// Resolve the effective `Thinking` effort for a step: an explicit user choice
/// (`fast` / `balanced` / `deep`) is always respected; when set to `auto`, the
/// engine steps effort up dynamically for planning, stuck/pivot recovery, and
/// multi-step tool chains instead of relying on forceful prompt wording.
pub(super) fn effective_thinking(
    configured: &str,
    mode: Mode,
    escalating: bool,
    step: u32,
) -> Thinking {
    let explicit = thinking_of(configured);
    if explicit != Thinking::Auto {
        return explicit;
    }
    if mode == Mode::Plan || escalating {
        Thinking::Deep
    } else if matches!(mode, Mode::Goal | Mode::Check) || step >= 2 {
        Thinking::Balanced
    } else {
        Thinking::Auto
    }
}

/// Short reason shown when a model is given up on, if its failure allows a
/// switch.
pub(super) fn switch_reason(kind: ErrorKind) -> Option<String> {
    match kind {
        ErrorKind::AuthInvalid => Some(coded("reason_auth_invalid", &[])),
        ErrorKind::QuotaExceeded => Some(coded("reason_quota_exceeded", &[])),
        ErrorKind::Unreachable => Some(coded("reason_unreachable", &[])),
        ErrorKind::Temporary => Some(coded("reason_temporary", &[])),
        // the service has no such model (or refuses the request): another model of the Bot may do
        ErrorKind::Unsupported => Some(coded("reason_unsupported", &[])),
        _ => None,
    }
}

pub(super) fn ms(since: Instant) -> u64 {
    u64::try_from(since.elapsed().as_millis()).unwrap_or(u64::MAX)
}

pub(super) fn model_ref(m: &BotModel) -> Value {
    json!({ "provider_id": m.provider_id, "model": m.model })
}

/// Optional tail progress reminder when a turn has consumed at least 75% of
/// its step budget (when the limit is at least 4 steps) or has been running
/// for 3+ minutes at periodic checkpoints. Returns `None` during normal short
/// turns so prompts stay uncluttered.
pub(super) fn budget_note(step: u32, allowed: u32, elapsed_secs: u64) -> Option<String> {
    let near_steps = allowed >= TURN_BUDGET_MIN_STEPS
        && u64::from(step) * 100 >= u64::from(allowed) * TURN_BUDGET_WARN_PCT;
    let long_running =
        elapsed_secs >= TURN_BUDGET_WARN_SECS && step.is_multiple_of(TURN_BUDGET_CHECKPOINT_EVERY);
    if near_steps || long_running {
        Some(crate::words::budget_progress(step, allowed, elapsed_secs))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn budget_note_stays_quiet_until_near_limit_or_long_checkpoint() {
        assert!(budget_note(1, 20, 5).is_none());
        assert!(budget_note(14, 20, 60).is_none());
        let near = budget_note(15, 20, 45).expect("75% step threshold");
        assert!(near.contains("15/20") && near.contains("45 秒"), "{near}");
        assert!(budget_note(4, 100, 200).is_none());
        let long = budget_note(5, 100, 200).expect("long checkpoint");
        assert!(long.contains("5/100"), "{long}");
    }

    #[test]
    fn effective_thinking_respects_explicit_choice_and_scales_auto_effort() {
        assert_eq!(
            effective_thinking("fast", Mode::Plan, true, 5),
            Thinking::Fast
        );
        assert_eq!(
            effective_thinking("deep", Mode::Plain, false, 1),
            Thinking::Deep
        );
        assert_eq!(
            effective_thinking("auto", Mode::Plain, false, 1),
            Thinking::Auto
        );
        assert_eq!(
            effective_thinking("auto", Mode::Plain, false, 2),
            Thinking::Balanced
        );
        assert_eq!(
            effective_thinking("auto", Mode::Goal, false, 1),
            Thinking::Balanced
        );
        assert_eq!(
            effective_thinking("auto", Mode::Check, false, 1),
            Thinking::Balanced
        );
        assert_eq!(
            effective_thinking("auto", Mode::Plan, false, 1),
            Thinking::Deep
        );
        assert_eq!(
            effective_thinking("auto", Mode::Plain, true, 1),
            Thinking::Deep
        );
    }
}
