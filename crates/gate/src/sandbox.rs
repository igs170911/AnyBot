//! The sandbox's list of forbidden paths, made from the same rules the gate
//! uses (FR-gate-18): one list of 「block」 file rules, never two. The
//! sandbox itself (Landlock, sandbox-exec) is built from this in `anybot-sandbox`.
//!
//! AnyBot's own data folder is on the list for every Bot in every mode, also
//! 「allow all」 (NFR-bot-3), so the list is never empty and a command always
//! starts in a sandbox where the machine has one. Where it has none, the
//! file tools still refuse the folder and the gate blocks a command that names
//! a path in it, in every mode; that is best effort, since a path a command
//! builds while it runs (from a variable, say) cannot be seen beforehand.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use anybot_core::{Mode, SandboxRules, path_text};
use anybot_store::GateRule;
use anybot_tools::paths::real_path;

use super::judge::Judgement;
use super::matcher::Outcome;
use super::path::expand_pattern;
use super::{PermissionGate, Setup, Why};

/// The pattern that closes AnyBot's own data folder `own`.
pub fn own_pattern(own: &Path) -> String {
    format!("{}/**", path_text(own).trim_end_matches('/'))
}

/// What of the data folder `own` a command may not read: all of it but the
/// skills' cache, whose scripts a trusted skill runs (FR-skill-16). Each other
/// entry is named; what appears in the folder later is closed too, since the
/// sandbox only opens what it was told about.
pub fn own_unreadable(own: &Path) -> Vec<String> {
    let base = path_text(own).trim_end_matches('/').to_owned();
    let cache = anybot_tools::paths::SKILLS_CACHE;
    let entries = match std::fs::read_dir(own) {
        Ok(d) if own.join(cache).is_dir() => d,
        _ => return vec![own_pattern(own)],
    };
    let mut out: Vec<String> = entries
        .flatten()
        .filter(|e| e.file_name() != cache)
        .map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            if e.path().is_dir() {
                format!("{base}/{name}/**")
            } else {
                format!("{base}/{name}")
            }
        })
        .collect();
    out.sort();
    out
}

/// What is closed on this machine whatever the rules and the mode say.
pub fn always_closed(machine: &str, own: &Path) -> SandboxRules {
    let mut out = SandboxRules::default();
    if machine == "host" {
        out.deny_read = own_unreadable(own);
        out.deny_write.push(own_pattern(own));
    }
    out
}

/// The paths the sandbox of this Bot keeps closed on `machine`: AnyBot's own
/// data folder (`own`), and the 「block」 file rules. In 「allow all」 mode
/// (`open = true`) only the data folder (FR-gate-17, NFR-bot-3).
pub fn sandbox_rules(
    rules: &[GateRule],
    machine: &str,
    open: bool,
    (home, work, own): (&Path, &Path, &Path),
) -> SandboxRules {
    collect(rules, (machine, open), always_closed(machine, own), &|t| {
        expand_pattern(t, home, work)
    })
}

/// What a hand is told to keep closed, patterns as written: the hand fills in
/// its own `~` and work folder, and closes its own data folder itself (FR-files-6).
pub fn hand_rules(rules: &[GateRule], machine: &str, open: bool) -> SandboxRules {
    collect(
        rules,
        (machine, open),
        SandboxRules::default(),
        &str::to_owned,
    )
}

/// `start` and the 「block」 file rules that apply on `machine`, each pattern passed through `expand`.
fn collect(
    rules: &[GateRule],
    (machine, open): (&str, bool),
    mut out: SandboxRules,
    expand: &dyn Fn(&str) -> String,
) -> SandboxRules {
    if open {
        return out;
    }
    for r in rules {
        let here = r.machine == "*" || r.machine == machine;
        if !r.enabled || r.result != "block" || r.category != "file" || !here {
            continue;
        }
        let pattern = expand(&r.target);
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
    (home, work, own): (&Path, &Path, &Path),
) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = always_closed(machine, own)
        .deny_read
        .into_iter()
        .map(|p| (path_text(own), p))
        .collect();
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
    /// What each hand is told to close for a Bot, as of the last call judged for it.
    by_hand: Mutex<HashMap<(i64, String), SandboxRules>>,
    missing: AtomicBool,
}

/// Put what `out` does not have yet at its end.
fn add_new<T: PartialEq>(out: &mut Vec<T>, more: Vec<T>) {
    for m in more {
        if !out.contains(&m) {
            out.push(m);
        }
    }
}

impl ClosedState {
    pub(super) fn remember(&self, bot_id: i64, rules: SandboxRules, names: Vec<(String, String)>) {
        if let Ok(mut m) = self.by_bot.lock() {
            m.insert(bot_id, (rules, names));
        }
    }

    pub(super) fn remember_hand(&self, bot_id: i64, machine: &str, rules: SandboxRules) {
        if let Ok(mut m) = self.by_hand.lock() {
            m.insert((bot_id, machine.to_owned()), rules);
        }
    }

    pub(super) fn hand(&self, bot_id: i64, machine: &str) -> SandboxRules {
        self.by_hand
            .lock()
            .ok()
            .and_then(|m| m.get(&(bot_id, machine.to_owned())).cloned())
            .unwrap_or_default()
    }

    pub(super) fn get(&self, bot_id: i64) -> Option<Kept> {
        self.by_bot
            .lock()
            .ok()
            .and_then(|m| m.get(&bot_id).cloned())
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

    /// Keep what the sandbox must close for the Bot, as of now. One Bot can work
    /// in several folders at once, a project in each conversation: `{workdir}`
    /// in a rule is closed in all of them (INV-work-2).
    pub(super) async fn remember_closed(&self, bot_id: i64, mode: Mode, rules: &[GateRule]) {
        let mut works = vec![self.work_folder(bot_id, None).await];
        let projects = self.inner.db.bot_projects(bot_id).await;
        works.extend(
            projects
                .unwrap_or_default()
                .iter()
                .map(|p| real_path(p, Path::new(p), Path::new(p))),
        );
        let open = mode == Mode::AllowAll;
        let (mut closed, mut names) = (SandboxRules::default(), Vec::new());
        for work in &works {
            let at = (
                self.inner.home.as_path(),
                work.as_path(),
                self.inner.own.as_path(),
            );
            let more = sandbox_rules(rules, "host", open, at);
            add_new(&mut closed.deny_read, more.deny_read);
            add_new(&mut closed.deny_write, more.deny_write);
            add_new(&mut names, rule_names(rules, "host", open, at));
        }
        self.inner.closed.remember(bot_id, closed, names);
    }

    /// Keep what the hand `machine` is to close for the Bot, as of this judging.
    pub(super) fn remember_hand(&self, bot_id: i64, machine: &str, setup: &Setup) {
        let rules = hand_rules(&setup.rules, machine, setup.mode == Mode::AllowAll);
        self.inner.closed.remember_hand(bot_id, machine, rules);
    }

    /// 「No sandbox」: a command the rules allow is asked instead. On a hand
    /// it is the hand that says whether it has one (FR-files-6).
    pub(super) async fn ask_if_unsandboxed(&self, j: &mut Judgement, tool: &str) {
        if tool != "shell" || j.mode != Mode::Rules || j.outcome != Outcome::Allow {
            return;
        }
        let missing = if j.machine == "host" {
            self.sandbox_missing()
        } else {
            self.hand_has_no_sandbox(&j.machine).await
        };
        if missing {
            (j.outcome, j.why) = (Outcome::Ask, Why::NoSandbox);
        }
    }

    /// Whether the hand `machine` reported that it cannot close commands in a sandbox (or is not known).
    async fn hand_has_no_sandbox(&self, machine: &str) -> bool {
        let Some(id) = anybot_store::parse_machine_ref(machine) else {
            return true;
        };
        match self.inner.db.get_machine(id).await {
            Ok(Some(m)) => {
                serde_json::from_str::<serde_json::Value>(&m.caps_json)
                    .ok()
                    .and_then(|c| c["sandbox"].as_bool())
                    != Some(true)
            }
            _ => true,
        }
    }
}

impl PermissionGate {
    /// What the sandbox closes for a Bot: as of its last judged call, or
    /// (none judged yet) at least AnyBot's own data folder.
    fn kept(&self, bot_id: i64) -> Kept {
        self.inner.closed.get(bot_id).unwrap_or_else(|| {
            let own = self.inner.own.as_path();
            let names = rule_names(&[], "host", true, (own, own, own));
            (always_closed("host", own), names)
        })
    }
}

impl anybot_tools::Closed for PermissionGate {
    fn closed(&self, bot_id: i64) -> SandboxRules {
        self.kept(bot_id).0
    }

    fn names(&self, bot_id: i64) -> Vec<(String, String)> {
        self.kept(bot_id).1
    }

    fn closed_on(&self, bot_id: i64, machine: &str) -> SandboxRules {
        self.inner.closed.hand(bot_id, machine)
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
            hook: Default::default(),
        }
    }

    // FR-gate-18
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
        let at = (Path::new("/h"), Path::new("/h/w"), Path::new("/h/own"));
        let s = sandbox_rules(&rules, "host", false, at);
        assert_eq!(s.deny_read, ["/h/own/**", "/h/.ssh/**", "/h/w/private/**"]);
        assert_eq!(s.deny_write, ["/h/own/**", "/h/.ssh/**", "/data/**"]);
    }

    // FR-gate-17
    #[test]
    fn the_own_data_folder_is_closed_even_in_allow_all_and_with_no_rules() {
        let at = (Path::new("/h"), Path::new("/h/w"), Path::new("/h/own/"));
        let rules = [rule("block", "*", "~/.ssh/**")];
        let open = sandbox_rules(&rules, "host", true, at);
        assert_eq!(open.deny_read, ["/h/own/**"]);
        assert_eq!(open.deny_write, ["/h/own/**"]);
        let none = sandbox_rules(&[], "host", false, at);
        assert!(!none.deny_read.is_empty() && !none.deny_write.is_empty());
        let names = rule_names(&rules, "host", true, at);
        assert_eq!(names, [("/h/own/".to_owned(), "/h/own/**".to_owned())]);
    }

    // FR-skill-16, NFR-bot-3
    #[test]
    fn of_the_data_folder_only_the_skills_cache_can_be_read() {
        let own = anybot_store::scratch::path("gate-tests", "own-unreadable");
        let _ = std::fs::remove_dir_all(&own);
        std::fs::create_dir_all(own.join("backups")).unwrap();
        std::fs::write(own.join("anybot.db"), "").unwrap();
        // no cache yet: the whole folder
        assert_eq!(own_unreadable(&own), [own_pattern(&own)]);
        std::fs::create_dir_all(own.join("skills-cache/7")).unwrap();
        let o = own.display();
        assert_eq!(
            own_unreadable(&own),
            [format!("{o}/anybot.db"), format!("{o}/backups/**")]
        );
        let s = always_closed("host", &own);
        assert_eq!(s.deny_write, [own_pattern(&own)]);
    }
}
