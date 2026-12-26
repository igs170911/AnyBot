//! The seams of the sandbox (#115): how a command is started, what to say when
//! it was blocked, what is closed and what is hidden.

use std::path::Path;

use anybot_core::SandboxRules;

/// What a sandbox may want to know about the command it wraps.
#[derive(Debug, Clone, Copy)]
pub struct SandboxCall<'a> {
    /// The Bot running it.
    pub bot_id: i64,
    /// Where it runs.
    pub work_dir: &'a Path,
    /// What the command printed, when asking whom to blame (empty before it ran).
    pub output: &'a str,
}

/// Runs commands inside a sandbox (FR-files-6). The default does not.
pub trait Sandbox: Send + Sync {
    /// The command line to start instead of `argv` (for example `argv`
    /// behind a `bwrap` prefix). Called for every command and terminal.
    fn wrap(&self, _call: &SandboxCall<'_>, argv: Vec<String>) -> Vec<String> {
        argv
    }

    /// The command line to start `argv` in the box: it can write only in the work folder and
    /// where builds keep their things, and has no network. `None` when this machine cannot do
    /// that; the command must not run then, since nobody was asked about it.
    fn boxed(&self, _call: &SandboxCall<'_>, _argv: Vec<String>) -> Option<Vec<String>> {
        None
    }

    /// The rule to blame when a command printed "Permission denied" (macOS: "Operation not permitted") and this
    /// sandbox is active; `None` when there is no sandbox.
    fn blame(&self, _call: &SandboxCall<'_>) -> Option<String> {
        None
    }
}

/// No sandbox on this machine.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoSandbox;

impl Sandbox for NoSandbox {}

/// Says which paths a Bot must not see in listings and searches (the gate's
/// 「擋」 rules, FR-files-18).
pub trait Hide: Send + Sync {
    /// Whether `path` (a real path) is hidden from `bot_id`.
    fn hidden(&self, bot_id: i64, path: &Path) -> bool;
}

/// What is closed to a Bot right now (the gate's 「block」 file rules).
pub trait Closed: Send + Sync {
    /// The patterns, with `~` and the work folder filled in.
    fn closed(&self, bot_id: i64) -> SandboxRules;
    /// The rules as the user wrote them, each with its pattern as the sandbox sees it.
    fn names(&self, bot_id: i64) -> Vec<(String, String)>;
    /// What the hand `machine` is told to close for a Bot, patterns as the
    /// rules wrote them (the hand fills in its own `~` and work folder).
    fn closed_on(&self, _bot_id: i64, _machine: &str) -> SandboxRules {
        SandboxRules::default()
    }
}
