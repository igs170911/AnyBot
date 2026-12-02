//! The seam for the sandbox (#115): how a command is started and what to say when it was blocked.

use std::path::Path;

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

    /// The rule to blame when a command printed "Permission denied" and this
    /// sandbox is active; `None` when there is no sandbox.
    fn blame(&self, _call: &SandboxCall<'_>) -> Option<String> {
        None
    }
}

/// No sandbox on this machine.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoSandbox;

impl Sandbox for NoSandbox {}
