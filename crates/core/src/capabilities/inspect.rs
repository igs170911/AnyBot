//! Inspecting a Bot's current settings and permission rules into its effective
//! capability bundle states and mismatch diagnostics.

use serde_json::{Value, json};

use super::{CapabilityId, CapabilityLevel, DEVELOP_COMMANDS};

/// Lightweight read-only view of one `gate_rules` row for [`inspect`].
#[derive(Debug, Clone, Copy)]
pub struct RuleSnap<'a> {
    /// Rule category.
    pub category: &'a str,
    /// Rule action.
    pub action: &'a str,
    /// Rule target.
    pub target: &'a str,
    /// Rule result (`allow` / `ask` / `block`).
    pub result: &'a str,
    /// Rule note tag.
    pub note: &'a str,
    /// Whether the rule is active.
    pub enabled: bool,
}

/// Detected inconsistency between a Bot's tool toggle and its permission rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CapabilityMismatch {
    /// Tool switch is on, but the capability has no enabled allow rules.
    ToolOnNoRules,
    /// Workspace delete is allowed, but an enabled wildcard `ask file delete **` overrides it.
    DeleteBlockedByWildcardAsk,
}

impl CapabilityMismatch {
    /// Wire identifier for the mismatch code.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ToolOnNoRules => "tool_on_no_rules",
            Self::DeleteBlockedByWildcardAsk => "delete_blocked_by_wildcard_ask",
        }
    }
}

/// Inspected state of one capability bundle for a Bot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapabilityState {
    /// Capability identifier.
    pub id: CapabilityId,
    /// Backing setting key (`bot.tools.*`).
    pub setting_key: &'static str,
    /// Current `bot.tools.*` boolean value.
    pub tool_enabled: bool,
    /// Derived effective capability level.
    pub level: CapabilityLevel,
    /// Available levels for this capability.
    pub levels: Vec<CapabilityLevel>,
    /// Number of enabled allow rules in this capability's categories.
    pub allow_rules: usize,
    /// Whether the tool switch and rules are fully aligned.
    pub aligned: bool,
    /// Optional mismatch code explaining why switch and rules disagree.
    pub mismatch: Option<CapabilityMismatch>,
}

impl CapabilityState {
    /// Serialize to JSON for the HTTP API.
    #[must_use]
    pub fn to_json(&self) -> Value {
        let levels: Vec<&'static str> = self.levels.iter().map(|l| l.as_str()).collect();
        json!({
            "id": self.id.as_str(),
            "setting_key": self.setting_key,
            "tool_enabled": self.tool_enabled,
            "level": self.level.as_str(),
            "levels": levels,
            "allow_rules": self.allow_rules,
            "aligned": self.aligned,
            "mismatch": self.mismatch.map(CapabilityMismatch::as_str),
        })
    }
}

/// Whether `r` is the default wildcard delete ask rule (`ask | file | delete | **`).
#[must_use]
pub fn is_wild_delete_ask(r: &RuleSnap<'_>) -> bool {
    r.category == "file"
        && r.action == "delete"
        && r.result == "ask"
        && r.target == "**"
        && r.note == "@unrecoverable"
}

fn has_allow(rules: &[RuleSnap<'_>], category: &str, action: &str, target: &str) -> bool {
    rules.iter().any(|r| {
        r.enabled
            && r.result == "allow"
            && r.category == category
            && (r.action == action || r.action == "*")
            && r.target == target
    })
}

/// Derive the effective [`CapabilityState`] of `id` from `tool_enabled` and `rules`.
#[must_use]
pub fn inspect(id: CapabilityId, tool_enabled: bool, rules: &[RuleSnap<'_>]) -> CapabilityState {
    let cats = id.categories();
    let allow_rules = rules
        .iter()
        .filter(|r| r.enabled && r.result == "allow" && cats.contains(&r.category))
        .count();
    let (level, mismatch) = if !tool_enabled {
        (CapabilityLevel::Off, None)
    } else {
        match id {
            CapabilityId::Files => inspect_files(rules, allow_rules),
            CapabilityId::Browser => inspect_browser(rules, allow_rules),
            CapabilityId::Screen => inspect_screen(rules, allow_rules),
            CapabilityId::Manage => (CapabilityLevel::On, None),
        }
    };
    CapabilityState {
        id,
        setting_key: id.setting_key(),
        tool_enabled,
        level,
        levels: id.levels().to_vec(),
        allow_rules,
        aligned: mismatch.is_none(),
        mismatch,
    }
}

fn inspect_files(
    rules: &[RuleSnap<'_>],
    allow_rules: usize,
) -> (CapabilityLevel, Option<CapabilityMismatch>) {
    if allow_rules == 0 {
        return (
            CapabilityLevel::Read,
            Some(CapabilityMismatch::ToolOnNoRules),
        );
    }
    let has_write = has_allow(rules, "file", "write", "{workdir}/**");
    let has_delete = has_allow(rules, "file", "delete", "{workdir}/**");
    let wild_delete_ask = rules.iter().any(|r| r.enabled && is_wild_delete_ask(r));
    let has_dev = DEVELOP_COMMANDS
        .iter()
        .all(|cmd| has_allow(rules, "command", "run", cmd));
    let mismatch =
        (has_delete && wild_delete_ask).then_some(CapabilityMismatch::DeleteBlockedByWildcardAsk);
    let level = if has_write && has_delete && has_dev {
        CapabilityLevel::Develop
    } else if has_write {
        CapabilityLevel::Workspace
    } else {
        CapabilityLevel::Read
    };
    (level, mismatch)
}

fn inspect_browser(
    rules: &[RuleSnap<'_>],
    allow_rules: usize,
) -> (CapabilityLevel, Option<CapabilityMismatch>) {
    if allow_rules == 0 {
        return (
            CapabilityLevel::Read,
            Some(CapabilityMismatch::ToolOnNoRules),
        );
    }
    let interact =
        has_allow(rules, "browser", "click", "*") && has_allow(rules, "browser", "type", "*");
    let level = if interact {
        CapabilityLevel::Interact
    } else {
        CapabilityLevel::Read
    };
    (level, None)
}

fn inspect_screen(
    rules: &[RuleSnap<'_>],
    allow_rules: usize,
) -> (CapabilityLevel, Option<CapabilityMismatch>) {
    if allow_rules == 0 {
        return (
            CapabilityLevel::Look,
            Some(CapabilityMismatch::ToolOnNoRules),
        );
    }
    let operate = has_allow(rules, "screen", "operate", "*");
    let level = if operate {
        CapabilityLevel::Operate
    } else {
        CapabilityLevel::Look
    };
    (level, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inspect_detects_missing_rules_and_wildcard_delete_conflict() {
        let empty: Vec<RuleSnap<'_>> = Vec::new();
        let s = inspect(CapabilityId::Files, true, &empty);
        assert!(!s.aligned);
        assert_eq!(s.mismatch, Some(CapabilityMismatch::ToolOnNoRules));
        assert_eq!(s.to_json()["mismatch"], "tool_on_no_rules");

        let conflicting = vec![
            RuleSnap {
                category: "file",
                action: "read",
                target: "{workdir}/**",
                result: "allow",
                note: "@workdir",
                enabled: true,
            },
            RuleSnap {
                category: "file",
                action: "write",
                target: "{workdir}/**",
                result: "allow",
                note: "@workdir",
                enabled: true,
            },
            RuleSnap {
                category: "file",
                action: "delete",
                target: "{workdir}/**",
                result: "allow",
                note: "user",
                enabled: true,
            },
            RuleSnap {
                category: "file",
                action: "delete",
                target: "**",
                result: "ask",
                note: "@unrecoverable",
                enabled: true,
            },
        ];
        let s = inspect(CapabilityId::Files, true, &conflicting);
        assert!(!s.aligned);
        assert_eq!(
            s.mismatch,
            Some(CapabilityMismatch::DeleteBlockedByWildcardAsk)
        );
        assert_eq!(s.to_json()["mismatch"], "delete_blocked_by_wildcard_ask");
    }
}
