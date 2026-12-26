//! Which kind of turn the person's latest message starts: planning, the approval of a plan, a check, or a plain one.

use crate::goal_words::{GOAL_ABANDON, GOAL_CLEAR, PLAN_ABANDON, PLAN_APPROVE, PLAN_CHANGE};

/// The kind of a turn, from the message that started it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Mode {
    /// Anything else.
    #[default]
    Plain,
    /// `/plan …`, or the plan sent back to be changed: only calls that look run.
    Plan,
    /// The person approved the plan.
    Approved,
    /// The person abandoned the proposed plan.
    Abandoned,
    /// `/goal …`: work to completion with independent verification.
    Goal,
    /// The person gave the open goal up (`/goal clear`, or the button).
    Dropped,
    /// A helper the Bot sent to find something out: only calls that look run (INV-help-1).
    Look,
    /// `/review …` in a project: what the conversation changed is read as if somebody else had written
    /// it, and what is wrong is marked; only calls that look or mark run (INV-review-1).
    Review,
    /// `/check …`: the check of the work runs at the end.
    Check,
}

impl Mode {
    /// Whether the turn is about reaching something: a model that only talks does not end it.
    pub(crate) fn to_the_end(self) -> bool {
        matches!(self, Self::Goal | Self::Approved | Self::Check)
    }
}

/// Whether `text` is the command `/name`, alone or followed by a space.
fn is_slash(text: &str, name: &str) -> bool {
    let Some(rest) = text.trim_start().strip_prefix('/') else {
        return false;
    };
    let typed = rest.split(char::is_whitespace).next().unwrap_or_default();
    typed.eq_ignore_ascii_case(name)
}

/// The argument after `/name`, trimmed, or `""` when none was typed.
pub(crate) fn slash_arg<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let rest = text.trim_start().strip_prefix('/')?;
    let typed = rest.split(char::is_whitespace).next().unwrap_or_default();
    if !typed.eq_ignore_ascii_case(name) {
        return None;
    }
    Some(rest[typed.len()..].trim())
}

/// Whether the message gives the goal up: only these words and nothing else, since the notes are emptied.
fn drops_goal(text: &str) -> bool {
    let said = text.trim().trim_end_matches(['。', '.', '！', '!']);
    said == GOAL_ABANDON
        || slash_arg(said, "goal")
            .is_some_and(|a| GOAL_CLEAR.iter().any(|w| a.eq_ignore_ascii_case(w)))
}

/// The kind of turn the person's message `user` starts. A member of a group chat answers with words only, so
/// its turns are plain.
pub(crate) fn mode_of(user: &str, in_group: bool) -> Mode {
    let t = user.trim_start();
    if in_group {
        Mode::Plain
    } else if is_slash(t, "plan") || t.starts_with(PLAN_CHANGE) {
        Mode::Plan
    } else if t.starts_with(PLAN_APPROVE) {
        Mode::Approved
    } else if t.starts_with(PLAN_ABANDON) {
        Mode::Abandoned
    } else if drops_goal(t) {
        Mode::Dropped
    } else if is_slash(t, "goal") {
        Mode::Goal
    } else if is_slash(t, "review") {
        Mode::Review
    } else if is_slash(t, "check") {
        Mode::Check
    } else {
        Mode::Plain
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mode_of_alone(user: &str) -> Mode {
        mode_of(user, false)
    }

    #[test]
    fn the_message_says_which_kind_of_turn_it_is() {
        assert_eq!(mode_of_alone("/plan 把官網改版"), Mode::Plan);
        assert_eq!(mode_of_alone("  /PLAN"), Mode::Plan);
        assert_eq!(mode_of_alone("計畫要改：第三步先備份"), Mode::Plan);
        assert_eq!(mode_of_alone("照這個計畫做"), Mode::Approved);
        assert_eq!(mode_of_alone("放棄計畫"), Mode::Abandoned);
        assert_eq!(mode_of_alone("/goal 把功能做完"), Mode::Goal);
        for t in [
            "放棄目標",
            "放棄目標。",
            "/goal clear",
            "/Goal 取消",
            " /goal 放棄 ",
        ] {
            assert_eq!(mode_of_alone(t), Mode::Dropped, "{t}");
        }
        assert_eq!(mode_of_alone("放棄目標市場好嗎"), Mode::Plain);
        assert_eq!(mode_of_alone("/goal clear the inbox"), Mode::Goal);
        assert_eq!(slash_arg("/goal 把功能做完", "goal"), Some("把功能做完"));
        assert_eq!(slash_arg("/plan   ", "plan"), Some(""));
        assert_eq!(slash_arg("/planet x", "plan"), None);
        assert_eq!(mode_of_alone("/planet 是什麼"), Mode::Plain);
        assert_eq!(mode_of_alone("幫我 /plan 一下"), Mode::Plain);
        assert_eq!(mode_of_alone(""), Mode::Plain);
        assert_eq!(
            mode_of("/plan x", true),
            Mode::Plain,
            "a group member only talks"
        );
    }

    #[test]
    fn a_check_and_a_review_are_turns_of_their_own() {
        assert_eq!(mode_of_alone("/check 首頁"), Mode::Check);
        assert_eq!(mode_of_alone("/review 金額"), Mode::Review);
        assert_eq!(mode_of_alone("/reviewer"), Mode::Plain);
    }
}
