//! Single source of truth for step, retry, verification, collaboration, and
//! background learning limits across every crate.
//!
//! All loop bounds and step ceilings live here so changing or auditing an
//! execution limit requires looking at one module instead of hunting through
//! `agent`, `provider`, `skills`, `store`, and `core`.

/// Minimum allowed value for `bot.max_steps`.
pub const TURN_MAX_STEPS_MIN: i64 = 1;
/// Maximum allowed value for `bot.max_steps`.
pub const TURN_MAX_STEPS_MAX: i64 = 100_000;
/// Default `bot.max_steps` before a turn pauses to ask the user.
pub const TURN_MAX_STEPS_DEFAULT: i64 = 8_000;
/// Consecutive identical tool calls that trigger the stuck pause card.
pub const TURN_STUCK_REPEAT: usize = 3;
/// Maximum times a response truncated at the output token ceiling is continued.
pub const TURN_MAX_CONTINUES: u32 = 3;
/// Maximum times an unfinished non-goal turn is nudged to keep going.
pub const TURN_MAX_GO_ON: u32 = 5;
/// Consecutive stops with an open `/goal` and no tool calls before pausing.
pub const TURN_GOAL_IDLE_MAX: u32 = 4;

/// Step consumption percentage at which a tail budget progress note is injected.
pub const TURN_BUDGET_WARN_PCT: u64 = 75;
/// Minimum `allowed` step limit required before the percentage warning fires.
pub const TURN_BUDGET_MIN_STEPS: u32 = 4;
/// Elapsed seconds after which periodic budget checkpoints appear.
pub const TURN_BUDGET_WARN_SECS: u64 = 180;
/// Step cadence for elapsed-time budget checkpoints.
pub const TURN_BUDGET_CHECKPOINT_EVERY: u32 = 5;

/// Context window percent at which background summarization starts.
pub const CONTEXT_START_PCT: u32 = 50;
/// Context window percent at which the loop waits for summarization.
pub const CONTEXT_STOP_PCT: u32 = 85;
/// Recent messages always kept verbatim during context collapsing.
pub const CONTEXT_KEEP_RECENT: usize = 6;
/// Window percent of old tool results accumulated before collapsing a batch.
pub const CONTEXT_COLLAPSE_BATCH_PCT: u32 = 10;
/// Concurrent threads of one Bot that run at once; the rest queue.
pub const MAX_CONCURRENT_THREADS: usize = 3;

/// Maximum independent verification rounds per `/goal` or `/check` turn.
pub const GOAL_MAX_CHECKS: u32 = 5;
/// Maximum times a non-`/goal` turn that already used tools is pushed to pivot.
pub const GOAL_MAX_BAIL_PIVOTS: u32 = 2;
/// Maximum read-only inspection calls inside one independent verification round.
pub const VERIFY_LOOK_STEPS: usize = 6;
/// Maximum times a reply breaking a text rule is sent back to be rewritten.
pub const REPLY_RULE_MAX_RETRIES: u32 = 2;
/// Maximum times the model is queried to evaluate text rules in one turn.
pub const REPLY_RULE_MAX_MODEL_ASKS: u32 = 3;

/// Retries after the first attempt for transient provider/network errors.
pub const PROVIDER_MAX_RETRIES: u32 = 3;

/// Minutes before each try by itself after a turn failed because the model service was away.
pub const FOLLOW_RETRY_MINUTES: [i64; 4] = [1, 5, 15, 60];
/// How many of those a workflow's card gets: its later runs wait in line meanwhile.
pub const FOLLOW_FLOW_TRIES: usize = 3;
/// Minutes before each try by itself after the service's quota was used up (plans open again after hours).
pub const FOLLOW_QUOTA_MINUTES: [i64; 3] = [60, 180, 300];
/// Times a Bot may plan to come back and look since the person last wrote.
pub const FOLLOW_MAX_CHECKS: usize = 12;
/// Furthest ahead a Bot may plan to come back, in seconds (a week).
pub const FOLLOW_MAX_SECS: u64 = 7 * 24 * 3600;
/// Shortest time between two repairs of one workflow, in milliseconds (a day).
pub const FLOW_REPAIR_EVERY_MS: i64 = 24 * 3600 * 1000;

/// Maximum member hand-offs caused by a single group chat message.
pub const GROUP_MAX_HANDOFFS: usize = 8;
/// Maximum Bots on one `ask_bot` delegation chain (caller plus two hops).
pub const DELEGATE_MAX_CHAIN: usize = 3;

/// Maximum tool-call steps loaded when inspecting one task detail.
pub const TASK_DETAIL_MAX_STEPS: usize = 2_000;
/// Minimum successful acting steps required before proposing a learned skill.
pub const LEARN_MIN_STEPS: usize = 5;
/// Minimum successful acting steps required to repair a skill after failure or correction.
pub const LEARN_REPAIR_MIN_STEPS: usize = 1;
/// Maximum recent acting steps inspected when distilling a learned skill.
pub const LEARN_MAX_STEPS: usize = 80;
/// Consecutive failures on a skill's current version before warning the Bot and UI.
pub const SKILL_FAIL_WARN_STREAK: usize = 3;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{SettingKind, find};

    // INV-limit-1
    #[test]
    fn step_and_loop_limits_are_consistent_with_settings_and_ordered() {
        let def = find("bot.max_steps").expect("bot.max_steps setting exists");
        assert!(matches!(
            def.kind,
            SettingKind::Int {
                min: TURN_MAX_STEPS_MIN,
                max: TURN_MAX_STEPS_MAX,
                default: TURN_MAX_STEPS_DEFAULT,
            }
        ));
        const {
            assert!(TURN_MAX_STEPS_MIN >= 1);
            assert!(TURN_MAX_STEPS_MIN <= TURN_MAX_STEPS_DEFAULT);
            assert!(TURN_MAX_STEPS_DEFAULT <= TURN_MAX_STEPS_MAX);
            assert!(TURN_STUCK_REPEAT >= 1);
            assert!(TURN_MAX_CONTINUES >= 1);
            assert!(TURN_MAX_GO_ON >= 1);
            assert!(TURN_GOAL_IDLE_MAX >= 1);
            assert!(TURN_BUDGET_WARN_PCT > 0 && TURN_BUDGET_WARN_PCT < 100);
            assert!(TURN_BUDGET_MIN_STEPS >= 2);
            assert!(TURN_BUDGET_CHECKPOINT_EVERY >= 1);
            assert!(CONTEXT_START_PCT < CONTEXT_STOP_PCT && CONTEXT_STOP_PCT <= 100);
            assert!(
                CONTEXT_COLLAPSE_BATCH_PCT > 0 && CONTEXT_COLLAPSE_BATCH_PCT <= CONTEXT_START_PCT
            );
            assert!(GOAL_MAX_CHECKS >= 1 && GOAL_MAX_BAIL_PIVOTS >= 1);
            assert!(VERIFY_LOOK_STEPS >= 1);
            assert!(REPLY_RULE_MAX_RETRIES >= 1 && REPLY_RULE_MAX_MODEL_ASKS >= 1);
            assert!(PROVIDER_MAX_RETRIES >= 1);
            assert!(FOLLOW_RETRY_MINUTES[0] >= 1 && FOLLOW_QUOTA_MINUTES[0] >= 1);
            assert!(FOLLOW_FLOW_TRIES <= FOLLOW_RETRY_MINUTES.len());
            assert!(FOLLOW_MAX_CHECKS >= 1 && FOLLOW_MAX_SECS > 600);
            assert!(FLOW_REPAIR_EVERY_MS > 0);
            assert!(GROUP_MAX_HANDOFFS >= 1 && DELEGATE_MAX_CHAIN >= 2);
            assert!(TASK_DETAIL_MAX_STEPS >= 1);
            assert!(LEARN_REPAIR_MIN_STEPS >= 1 && LEARN_REPAIR_MIN_STEPS <= LEARN_MIN_STEPS);
            assert!(LEARN_MIN_STEPS >= 1 && LEARN_MIN_STEPS < LEARN_MAX_STEPS);
            assert!(SKILL_FAIL_WARN_STREAK >= 1);
            assert!(crate::MAX_RETRIES == REPLY_RULE_MAX_RETRIES);
            assert!(crate::MAX_MODEL_ASKS == REPLY_RULE_MAX_MODEL_ASKS);
        }
    }
}
