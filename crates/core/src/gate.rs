//! The permission gate's vocabulary: modes, rule categories, actions, results.

/// What a Bot's permission mode says (setting `bot.permission_mode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Ask about everything the rules do not block.
    AskAll,
    /// Follow the rules; ask when none fits.
    Rules,
    /// Allow everything, even what a rule blocks.
    AllowAll,
}

impl Mode {
    /// The setting's value for this mode.
    pub fn name(self) -> &'static str {
        match self {
            Self::AskAll => "ask_all",
            Self::Rules => "rules",
            Self::AllowAll => "allow_all",
        }
    }

    /// The mode a setting value names; anything unknown is the safe middle one.
    pub fn parse(s: &str) -> Self {
        match s {
            "ask_all" => Self::AskAll,
            "allow_all" => Self::AllowAll,
            _ => Self::Rules,
        }
    }
}

/// Rule categories and the actions each one has. A rule's action may also be
/// `*` for every action of its category.
pub const CATEGORIES: &[(&str, &[&str])] = &[
    ("file", &["read", "write", "delete"]),
    ("command", &["run"]),
    (
        "browser",
        &[
            "open", "read", "click", "type", "upload", "download", "eval", "submit",
        ],
    ),
    ("screen", &["look", "operate"]),
    ("mcp", &["call"]),
    ("attachment", &["upload"]),
    ("secret", &["list", "fill"]),
    ("tool", &["run"]),
    ("bot", &["ask"]),
];

/// What a rule decides, strongest first.
pub const RESULTS: &[&str] = &["block", "ask", "allow"];

/// Why a rule was refused: a code the web translates.
pub fn check_rule(
    category: &str,
    action: &str,
    target: &str,
    machine: &str,
    result: &str,
) -> Result<(), &'static str> {
    let Some((_, actions)) = CATEGORIES.iter().find(|(c, _)| *c == category) else {
        return Err("bad_category");
    };
    if action != "*" && !actions.contains(&action) {
        return Err("bad_action");
    }
    if !RESULTS.contains(&result) {
        return Err("bad_result");
    }
    if target.trim().is_empty() || target.len() > 500 {
        return Err("bad_target");
    }
    if machine.trim().is_empty() || machine.len() > 100 {
        return Err("bad_machine");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_are_checked_against_the_vocabulary() {
        assert!(check_rule("file", "read", "~/x/**", "*", "block").is_ok());
        assert!(check_rule("file", "*", "x", "host", "ask").is_ok());
        assert_eq!(
            check_rule("nope", "read", "x", "*", "ask"),
            Err("bad_category")
        );
        assert_eq!(
            check_rule("command", "read", "x", "*", "ask"),
            Err("bad_action")
        );
        assert_eq!(
            check_rule("file", "read", "x", "*", "maybe"),
            Err("bad_result")
        );
        assert_eq!(
            check_rule("file", "read", " ", "*", "ask"),
            Err("bad_target")
        );
    }

    #[test]
    fn modes_round_trip_and_unknown_is_rules() {
        for m in [Mode::AskAll, Mode::Rules, Mode::AllowAll] {
            assert_eq!(Mode::parse(m.name()), m);
        }
        assert_eq!(Mode::parse("???"), Mode::Rules);
    }
}
