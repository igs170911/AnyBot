//! The sandbox the file tools start commands with.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use anybot_core::{CASE_INSENSITIVE_FS, glob_match, path_text};
use anybot_tools::{Closed, Hide, Sandbox, SandboxCall};

use super::spec::Spec;
use super::{LAUNCH_ARG, profile, words};

/// How this machine can sandbox a command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Engine {
    /// Linux with Landlock: commands start through `launcher` (the `anybot` binary).
    Landlock {
        /// The program that is the launcher.
        launcher: PathBuf,
    },
    /// macOS: `sandbox-exec`.
    SandboxExec,
    /// No sandbox here.
    None,
}

impl Engine {
    /// What this machine has (`launcher` is used on Linux).
    pub fn detect(launcher: PathBuf) -> Self {
        #[cfg(target_os = "linux")]
        if super::landlock_sys::available() {
            return Self::Landlock { launcher };
        }
        #[cfg(target_os = "macos")]
        if Path::new("/usr/bin/sandbox-exec").exists() {
            return Self::SandboxExec;
        }
        drop(launcher);
        Self::None
    }

    /// Whether commands are really kept in.
    pub fn available(&self) -> bool {
        !matches!(self, Self::None)
    }

    /// A code the web translates.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Landlock { .. } => "landlock",
            Self::SandboxExec => "sandbox_exec",
            Self::None => "none",
        }
    }
}

/// The sandbox: starts commands behind the launcher, hides what is closed.
pub struct Jail {
    engine: Engine,
    closed: Arc<dyn Closed>,
    home: PathBuf,
}

impl Jail {
    /// A sandbox with `engine` closing what `closed` says; wildcard patterns are searched from `home`.
    pub fn new(engine: Engine, closed: Arc<dyn Closed>, home: PathBuf) -> Self {
        Self {
            engine,
            closed,
            home,
        }
    }

    fn spec(&self, call: &SandboxCall<'_>) -> Spec {
        let r = self.closed.closed(call.bot_id);
        Spec {
            deny_read: r.deny_read,
            deny_write: r.deny_write,
            work: call.work_dir.to_path_buf(),
            home: self.home.clone(),
        }
    }
}

impl Sandbox for Jail {
    fn wrap(&self, call: &SandboxCall<'_>, argv: Vec<String>) -> Vec<String> {
        if !self.engine.available() {
            return argv;
        }
        let spec = self.spec(call);
        if spec.is_open() {
            return argv;
        }
        match &self.engine {
            Engine::Landlock { launcher } => {
                let mut out = vec![launcher.to_string_lossy().into_owned(), LAUNCH_ARG.into()];
                out.extend(spec.to_args());
                out.push("--".into());
                out.extend(argv);
                out
            }
            Engine::SandboxExec => {
                let mut out = vec![
                    "/usr/bin/sandbox-exec".to_owned(),
                    "-p".into(),
                    profile(&spec.deny_read, &spec.deny_write),
                ];
                out.extend(argv);
                out
            }
            Engine::None => argv,
        }
    }

    fn blame(&self, call: &SandboxCall<'_>) -> Option<String> {
        if !self.engine.available() || self.spec(call).is_open() {
            return None;
        }
        let named = self.closed.names(call.bot_id);
        // the rules that fit a path the command printed; when none does, all of them
        let paths = printed_paths(call.output, call.work_dir);
        let hit: Vec<&(String, String)> = named
            .iter()
            .filter(|(_, pat)| paths.iter().any(|p| glob_match(pat, p)))
            .collect();
        let list: Vec<&(String, String)> = if hit.is_empty() {
            named.iter().collect()
        } else {
            hit
        };
        let shown: Vec<&str> = list.iter().take(3).map(|(n, _)| n.as_str()).collect();
        let more = if list.len() > 3 { "…" } else { "" };
        Some(words::rule(&format!("{}{more}", shown.join("、"))))
    }
}

impl Hide for Jail {
    fn hidden(&self, bot_id: i64, path: &Path) -> bool {
        let fold = |s: &str| {
            if CASE_INSENSITIVE_FS {
                s.to_lowercase()
            } else {
                s.to_owned()
            }
        };
        let text = fold(&path_text(path));
        let rules = self.closed.closed(bot_id);
        rules.deny_read.iter().any(|p| glob_match(&fold(p), &text))
    }
}

/// The words of `output` read as paths (a relative one is from `work`).
fn printed_paths(output: &str, work: &Path) -> Vec<String> {
    let quotes = |c: char| matches!(c, '\'' | '"' | '`' | '(' | ')' | ',');
    output
        .split(|c: char| c.is_whitespace() || c == ':')
        .map(|w| w.trim_matches(quotes))
        .filter(|w| !w.is_empty())
        .map(|w| {
            if w.starts_with('/') {
                w.to_owned()
            } else {
                work.join(w).to_string_lossy().into_owned()
            }
        })
        .collect()
}
