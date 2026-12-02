//! The sandbox's list of forbidden paths, made from the same rules the gate
//! uses (FR-gate-18): one list of 「block」 file rules, never two. The
//! sandbox itself (Landlock, sandbox-exec) is built in #115 from this.

use std::path::Path;

use anybot_store::GateRule;
use serde_json::{Value, json};

use super::path::expand_pattern;

/// Paths a command may neither read nor write, as glob patterns with `~` and
/// the work folder filled in.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SandboxRules {
    /// Patterns the sandbox keeps unreadable.
    pub deny_read: Vec<String>,
    /// Patterns the sandbox keeps unwritable (write and delete rules).
    pub deny_write: Vec<String>,
}

impl SandboxRules {
    /// As the API sends it.
    pub fn to_json(&self) -> Value {
        json!({ "deny_read": self.deny_read, "deny_write": self.deny_write })
    }
}

/// The paths the sandbox of this Bot keeps closed on `machine`. In
/// 「allow all」 mode nothing is closed (FR-gate-17), so pass `open = true`.
pub fn sandbox_rules(
    rules: &[GateRule],
    machine: &str,
    open: bool,
    home: &Path,
    work: &Path,
) -> SandboxRules {
    let mut out = SandboxRules::default();
    if open {
        return out;
    }
    for r in rules {
        let here = r.machine == "*" || r.machine == machine;
        if !r.enabled || r.result != "block" || r.category != "file" || !here {
            continue;
        }
        let pattern = expand_pattern(&r.target, home, work);
        if matches!(r.action.as_str(), "read" | "*") && !out.deny_read.contains(&pattern) {
            out.deny_read.push(pattern.clone());
        }
        if matches!(r.action.as_str(), "write" | "delete" | "*")
            && !out.deny_write.contains(&pattern)
        {
            out.deny_write.push(pattern);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(result: &str, action: &str, target: &str) -> GateRule {
        GateRule {
            id: 1,
            bot_id: 1,
            category: "file".into(),
            action: action.into(),
            target: target.into(),
            machine: "*".into(),
            result: result.into(),
            note: String::new(),
            enabled: true,
            hits: 0,
            last_hit_ms: None,
        }
    }

    #[test]
    fn only_enabled_block_rules_for_files_make_the_list() {
        let mut off = rule("block", "*", "/off/**");
        off.enabled = false;
        let rules = [
            rule("block", "*", "~/.ssh/**"),
            rule("block", "read", "{workdir}/private/**"),
            rule("block", "delete", "/data/**"),
            rule("allow", "read", "/ok/**"),
            rule("ask", "write", "/ask/**"),
            off,
        ];
        let s = sandbox_rules(&rules, "host", false, Path::new("/h"), Path::new("/h/w"));
        assert_eq!(s.deny_read, ["/h/.ssh/**", "/h/w/private/**"]);
        assert_eq!(s.deny_write, ["/h/.ssh/**", "/data/**"]);
        let open = sandbox_rules(&rules, "host", true, Path::new("/h"), Path::new("/h/w"));
        assert_eq!(open, SandboxRules::default());
    }
}
