//! The sandbox's list of forbidden paths, made from the same rules the gate
//! uses (FR-gate-18): one list of 「block」 file rules, never two. The
//! sandbox itself (Landlock, sandbox-exec) is built from this in `crate::sandbox`.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use anybot_core::Mode;
use anybot_store::GateRule;
use serde_json::{Value, json};

use super::judge::Judgement;
use super::matcher::Outcome;
use super::path::expand_pattern;
use super::{PermissionGate, Setup, Why};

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

/// The rule targets (as written) that make [`sandbox_rules`] for `machine`.
pub(super) fn rule_names(
    rules: &[GateRule],
    machine: &str,
    open: bool,
    home: &Path,
    work: &Path,
) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for r in rules {
        let here = r.machine == "*" || r.machine == machine;
        let blocks = r.enabled && r.result == "block" && r.category == "file";
        let named = (r.target.clone(), expand_pattern(&r.target, home, work));
        if !open && blocks && here && !out.contains(&named) {
            out.push(named);
        }
    }
    out
}

/// What the sandbox reads without waiting (it starts a command in a plain
/// function): each Bot's closed paths as of its last judged call, and whether
/// this machine has a sandbox at all (FR-gate-19).
/// The closed paths of a Bot, and the rules behind them as (as written, as the sandbox sees it).
type Kept = (SandboxRules, Vec<(String, String)>);

#[derive(Default)]
pub(super) struct ClosedState {
    by_bot: Mutex<HashMap<i64, Kept>>,
    missing: AtomicBool,
}

impl ClosedState {
    pub(super) fn remember(&self, bot_id: i64, rules: SandboxRules, names: Vec<(String, String)>) {
        if let Ok(mut m) = self.by_bot.lock() {
            m.insert(bot_id, (rules, names));
        }
    }

    pub(super) fn get(&self, bot_id: i64) -> Kept {
        self.by_bot
            .lock()
            .ok()
            .and_then(|m| m.get(&bot_id).cloned())
            .unwrap_or_default()
    }

    pub(super) fn set_missing(&self, missing: bool) {
        self.missing.store(missing, Ordering::Relaxed);
    }

    pub(super) fn is_missing(&self) -> bool {
        self.missing.load(Ordering::Relaxed)
    }
}

impl PermissionGate {
    /// Tell the gate whether this machine has a sandbox (FR-gate-19). Without
    /// one, 「rules」 mode asks about every command.
    #[must_use]
    pub fn with_sandbox_support(self, available: bool) -> Self {
        self.inner.closed.set_missing(!available);
        self
    }

    /// Whether this machine has no sandbox.
    pub fn sandbox_missing(&self) -> bool {
        self.inner.closed.is_missing()
    }

    /// Keep what the sandbox must close for the Bot, as of this judging.
    pub(super) fn remember_closed(&self, bot_id: i64, setup: &Setup) {
        let open = setup.mode == Mode::AllowAll;
        let (home, work) = (self.inner.home.as_path(), setup.work.as_path());
        let rules = sandbox_rules(&setup.rules, "host", open, home, work);
        let names = rule_names(&setup.rules, "host", open, home, work);
        self.inner.closed.remember(bot_id, rules, names);
    }

    /// 「No sandbox」: a command the rules allow is asked instead.
    pub(super) fn ask_if_unsandboxed(&self, j: &mut Judgement, tool: &str) {
        let runs_here = tool == "shell" && j.machine == "host";
        if self.sandbox_missing()
            && runs_here
            && j.mode == Mode::Rules
            && j.outcome == Outcome::Allow
        {
            (j.outcome, j.why) = (Outcome::Ask, Why::NoSandbox);
        }
    }
}

impl crate::sandbox::Closed for PermissionGate {
    fn closed(&self, bot_id: i64) -> SandboxRules {
        self.inner.closed.get(bot_id).0
    }

    fn names(&self, bot_id: i64) -> Vec<(String, String)> {
        self.inner.closed.get(bot_id).1
    }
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
