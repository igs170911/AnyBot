//! Which kind of turn the person's latest message starts: planning, the approval of a plan, a check, or a plain one.

use crate::goal_words::{PLAN_APPROVE, PLAN_CHANGE};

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
    /// `/check …`: the check of the work runs at the end.
    Check,
}

/// Whether `text` is the command `/name`, alone or followed by a space.
fn is_slash(text: &str, name: &str) -> bool {
    let Some(rest) = text.trim_start().strip_prefix('/') else {
        return false;
    };
    let typed = rest.split(char::is_whitespace).next().unwrap_or_default();
    typed.eq_ignore_ascii_case(name)
}

/// The kind of turn the person's message `user` starts.
pub(crate) fn mode_of(user: &str) -> Mode {
    let t = user.trim_start();
    if is_slash(t, "plan") || t.starts_with(PLAN_CHANGE) {
        Mode::Plan
    } else if t.starts_with(PLAN_APPROVE) {
        Mode::Approved
    } else if is_slash(t, "check") {
        Mode::Check
    } else {
        Mode::Plain
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_message_says_which_kind_of_turn_it_is() {
        assert_eq!(mode_of("/plan 把官網改版"), Mode::Plan);
        assert_eq!(mode_of("  /PLAN"), Mode::Plan);
        assert_eq!(mode_of("計畫要改：第三步先備份"), Mode::Plan);
        assert_eq!(mode_of("照這個計畫做"), Mode::Approved);
        assert_eq!(mode_of("/check 首頁"), Mode::Check);
        assert_eq!(mode_of("/planet 是什麼"), Mode::Plain);
        assert_eq!(mode_of("幫我 /plan 一下"), Mode::Plain);
        assert_eq!(mode_of(""), Mode::Plain);
    }
}
