//! The box: a command of a coding conversation that no rule is about runs
//! without a card when the sandbox keeps it in the project (INV-box-1, 2).
//!
//! What makes that safe is the box, not a guess about the command: it can
//! write only in the project and where builds keep their things, and has no
//! network (`anybot-sandbox`). So it may also be a command the gate cannot
//! follow (`python - <<EOF`, a loop). Still asked, as always: what a rule asks
//! about, a file it names outside the project, a command that is given a
//! secret, one that needs somebody at a terminal, and one the Bot says needs
//! more than the box (`outside`), which is how it asks after the box refused.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use anybot_core::Mode;
use anybot_core::capabilities::{CapabilityId, CapabilityLevel, RuleSnap, inspect};
use anybot_store::GateRule;
use anybot_tools::GateCall;

use super::judge::Judgement;
use super::matcher::Outcome;
use super::{PermissionGate, Setup, Why, project_thread};

/// The category our own command tool is judged with. An external agent's own command has none:
/// it runs by itself, where this box is not.
const OURS: &str = "files";

/// Programs that cannot do their work in the box (they talk to another computer or to a service of
/// this one), asked about at once; and `git`, whose commands with no rule rewrite what the person has.
const OUTSIDE: &[&str] = &[
    "git",
    "gh",
    "glab",
    "curl",
    "wget",
    "http",
    "ssh",
    "scp",
    "sftp",
    "rsync",
    "ftp",
    "nc",
    "ncat",
    "telnet",
    "ping",
    "dig",
    "nslookup",
    "docker",
    "docker-compose",
    "podman",
    "kubectl",
    "helm",
    "terraform",
    "aws",
    "gcloud",
    "az",
    "systemctl",
    "service",
    "journalctl",
    "crontab",
    "at",
    "pip",
    "pip3",
    "pipx",
    "uv",
    "poetry",
    "conda",
    "gem",
    "bundle",
    "composer",
    "apt",
    "apt-get",
    "dnf",
    "pacman",
    "brew",
    "snap",
    "flatpak",
    "psql",
    "mysql",
    "redis-cli",
    "mongosh",
    "open",
    "xdg-open",
    "kill",
    "pkill",
    "killall",
];

/// Whether this machine has the box.
#[derive(Default)]
pub(super) struct BoxState(AtomicBool);

impl PermissionGate {
    /// Tell the gate whether this machine can keep a command in its project with no network.
    #[must_use]
    pub fn with_box_support(self, available: bool) -> Self {
        self.inner.boxes.0.store(available, Ordering::Relaxed);
        self
    }

    /// A command that would be asked only because no rule is about it: let through, in the box.
    pub(super) async fn box_it(&self, j: &mut Judgement, call: &GateCall, setup: &Setup) {
        if !self.inner.boxes.0.load(Ordering::Relaxed)
            || !fits(j)
            || !plain(call)
            || !develops(&setup.rules)
        {
            return;
        }
        let project = anybot_tools::paths::project_dir(&self.inner.db, project_thread(call)).await;
        if project.is_some_and(|p| narrow(&p, &self.inner.home)) {
            (j.outcome, j.why) = (Outcome::Allow, Why::Boxed);
        }
    }
}

/// Whether nothing but the missing rule for a command stands in the way.
fn fits(j: &Judgement) -> bool {
    j.mode == Mode::Rules
        && j.outcome == Outcome::Ask
        && j.machine == "host"
        && matches!(j.why, Why::NoRule | Why::Unreadable)
        && j.unreadable != Some("empty")
        && j.results.iter().all(|(a, v)| {
            v.outcome == Outcome::Allow
                || (v.outcome == Outcome::Ask
                    && v.rule.is_none()
                    && ((a.category == "command" && !goes_out(&a.words))
                        || (a.category == "file" && a.target.starts_with("/tmp/"))))
        })
}

fn goes_out(words: &[String]) -> bool {
    words.first().is_none_or(|w| {
        let name = w.rsplit('/').next().unwrap_or(w).to_lowercase();
        OUTSIDE.contains(&name.as_str())
    })
}

/// Whether it is our own command tool, with nothing that the box would break or let out.
fn plain(call: &GateCall) -> bool {
    let set = |k: &str| {
        let v = &call.args[k];
        !(v.is_null() || v == false || v.as_array().is_some_and(Vec::is_empty))
    };
    let secret = call.args["command"]
        .as_str()
        .is_none_or(|c| c.contains("{{secret"));
    call.tool == "shell"
        && call.category.as_deref() == Some(OURS)
        && !secret
        && !["outside", "interactive", "env"].into_iter().any(set)
}

/// Whether the person lets this Bot build and test by itself (檔案與指令＝「開發」).
fn develops(rules: &[GateRule]) -> bool {
    let snaps: Vec<RuleSnap<'_>> = rules
        .iter()
        .map(|r| RuleSnap {
            category: &r.category,
            action: &r.action,
            target: &r.target,
            result: &r.result,
            note: &r.note,
            enabled: r.enabled,
        })
        .collect();
    inspect(CapabilityId::Files, true, &snaps).level == CapabilityLevel::Develop
}

/// Whether the project is a folder of its own: not the home folder or one around it.
fn narrow(project: &Path, home: &Path) -> bool {
    !home.starts_with(project) && project.parent().is_some()
}

#[cfg(test)]
mod tests;
