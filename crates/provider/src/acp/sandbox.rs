//! Whether an agent that runs its own commands in bubblewrap (Codex) can do so
//! here: Ubuntu 23.10 and newer refuse the sandbox until an AppArmor rule
//! allows it, and then the agent can run no command and write no file. The
//! person is told once per session where to turn it on (the 「這台電腦」
//! card's `agent_sandbox`).

use std::process::{Command, Stdio};

/// The kinds of agent that start their commands in bubblewrap on Linux.
fn uses_bwrap(kind: &str) -> bool {
    kind == "codex"
}

/// Whether `bwrap` can make its sandbox (a new network and user namespace).
fn bwrap_works(program: &str) -> bool {
    Command::new(program)
        .args(["--unshare-net", "--ro-bind", "/", "/", "true"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// The notice for an agent of `kind` called `name` that cannot run its
/// commands here, with `program` as the sandbox; `None` when all is well.
pub(super) fn blocked_notice_with(kind: &str, name: &str, program: &str) -> Option<String> {
    (!starts_with(kind, program))
        .then(|| anybot_core::coded("agent_sandbox_blocked", &[("name", name)]))
}

/// Whether an agent of `kind` can start its own sandbox here (`program` as
/// the sandbox); agents that use none always can.
pub(super) fn starts_with(kind: &str, program: &str) -> bool {
    !(cfg!(target_os = "linux") && uses_bwrap(kind) && !bwrap_works(program))
}

/// [`starts_with`] for this computer's `bwrap`.
pub(super) fn starts(kind: &str) -> bool {
    starts_with(kind, "bwrap")
}

/// [`blocked_notice_with`] for this computer's `bwrap`.
pub(super) fn blocked_notice(kind: &str, name: &str) -> Option<String> {
    blocked_notice_with(kind, name, "bwrap")
}

#[cfg(test)]
mod tests {
    use super::{blocked_notice_with, starts_with};

    #[test]
    fn a_confining_mode_only_counts_where_the_sandbox_starts() {
        // a refused bwrap leaves Codex's commands unconfined: they go to the rules
        assert!(starts_with("codex", "true"));
        assert_eq!(starts_with("codex", "false"), !cfg!(target_os = "linux"));
        assert!(starts_with("cursor", "false"), "it uses no bwrap");
    }

    #[test]
    fn only_a_bubblewrap_agent_whose_sandbox_fails_is_told() {
        // `false` stands for a bwrap the system refuses, `true` for one that works
        let told = blocked_notice_with("codex", "Codex", "false");
        if cfg!(target_os = "linux") {
            assert!(
                told.is_some_and(|t| t.contains("agent_sandbox_blocked") && t.contains("Codex"))
            );
        } else {
            assert!(told.is_none());
        }
        assert!(blocked_notice_with("codex", "Codex", "true").is_none());
        assert!(blocked_notice_with("cursor", "Cursor", "false").is_none());
        assert_eq!(
            blocked_notice_with("codex", "Codex", "no-such-program-here").is_some(),
            cfg!(target_os = "linux")
        );
    }
}
