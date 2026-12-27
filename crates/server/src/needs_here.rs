//! What this computer has of the list of what AnyBot needs (FR-set-34):
//! checked once at every start, and 「安裝」 runs the same `install.sh` the
//! one-step install is (FR-set-33), built into the program.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use anybot_tools::needs::{Probe, Report, check};
use tokio::io::AsyncWriteExt;

use crate::hand::has_screen;

/// The installer, the same file as the one-step install.
const SCRIPT: &str = include_str!("../../../install.sh");
/// Longest an install may take (a package manager on a slow line).
const INSTALL_TIMEOUT: Duration = Duration::from_secs(30 * 60);

/// Check this computer (the screen tool's driver is as the list leaves it; callers that know better put it in).
pub(crate) async fn report() -> Report {
    tokio::task::spawn_blocking(|| check(&Probe::here(has_screen())))
        .await
        .unwrap_or_default()
}

/// The line written to the log at start: what is missing, or nothing.
pub(crate) fn startup_line(report: &Report) -> Option<String> {
    let lacking = report.lacking();
    (!lacking.is_empty()).then(|| {
        format!(
            "this computer lacks: {} (Manage > System > This computer can install them)",
            lacking.join(", ")
        )
    })
}

/// How an install went.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Outcome {
    /// The command to run by hand for what needs rights there was no way to ask for.
    pub command: Option<String>,
    /// The installer's last words when it failed.
    pub failed: Option<String>,
}

impl Outcome {
    /// The command for the system packages, when it is one that `sudo` can be given.
    pub fn root_line(&self) -> Option<&str> {
        self.command.as_deref().and_then(root_line)
    }

    /// Do what the installer had no rights for with `sudo` (the program at `sudo`) and the person's password.
    /// `false` when it is the wrong password; nothing is tried without a password or a command.
    pub async fn finish_as_root(&mut self, sudo: &Path, password: Option<&str>) -> bool {
        let (Some(line), Some(password)) = (self.root_line(), password) else {
            return true;
        };
        match as_root(sudo, line, password).await {
            Root::Done => self.command = None,
            Root::WrongPassword => return false,
            Root::Failed(why) => self.failed = Some(why),
        }
        true
    }
}

/// Where to install: the probe's root and home, AnyBot's data folder (the
/// install log), and whether a password may be asked for on this desktop.
pub(crate) struct Target<'a> {
    pub probe: &'a Probe,
    pub data: &'a Path,
    pub ask_password: bool,
    /// Whether system packages are wanted (or told how to get); without, only what takes no password.
    pub packages: bool,
}

/// `pkexec` asks for the password in a window of the desktop: only with a desktop and `pkexec` on it.
pub(crate) fn can_ask_password(probe: &Probe) -> bool {
    probe.desktop
        && ["usr/bin/pkexec", "bin/pkexec"]
            .iter()
            .any(|p| probe.root.join(p).is_file())
}

fn args(t: &Target<'_>) -> Vec<String> {
    let mut v: Vec<String> = ["-s", "--", "needs", "--yes", "--sudo"]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
    v.push(if t.ask_password { "pkexec" } else { "none" }.to_owned());
    v.push("--desktop".to_owned());
    v.push(if t.probe.desktop { "yes" } else { "no" }.to_owned());
    v.push("--data".to_owned());
    v.push(t.data.display().to_string());
    if !t.packages {
        v.push("--skip-packages".to_owned());
    }
    if t.probe.root != Path::new("/") {
        v.push("--root".to_owned());
        v.push(t.probe.root.display().to_string());
    }
    v
}

/// What the installer said: the `need:` line, and the last line when it failed.
pub(crate) fn outcome(out: &str, ok: bool) -> Outcome {
    let command = out
        .lines()
        .find_map(|l| l.strip_prefix("need: "))
        .map(str::to_owned);
    let failed = (!ok).then(|| {
        out.lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("")
            .to_owned()
    });
    Outcome { command, failed }
}

/// Run the installer for what is missing (FR-set-33).
pub(crate) async fn install(t: &Target<'_>) -> Outcome {
    let child = tokio::process::Command::new("/bin/sh")
        .args(args(t))
        .env("HOME", &t.probe.home)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn();
    let mut child = match child {
        Ok(c) => c,
        Err(e) => return outcome(&e.to_string(), false),
    };
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(SCRIPT.as_bytes()).await;
    }
    match tokio::time::timeout(INSTALL_TIMEOUT, child.wait_with_output()).await {
        Ok(Ok(o)) => {
            let text = format!(
                "{}{}",
                String::from_utf8_lossy(&o.stdout),
                String::from_utf8_lossy(&o.stderr)
            );
            outcome(&text, o.status.success())
        }
        Ok(Err(e)) => outcome(&e.to_string(), false),
        Err(_) => outcome("timed out", false),
    }
}

/// What the installer prints for the system packages it could not install itself (`need: sudo sh -c '…'`):
/// the command line inside.
fn root_line(command: &str) -> Option<&str> {
    command.strip_prefix("sudo sh -c '")?.strip_suffix('\'')
}

/// How installing the system packages with the person's password went.
#[derive(Debug, PartialEq, Eq)]
enum Root {
    Done,
    WrongPassword,
    Failed(String),
}

/// Run `line` as the administrator with `sudo`, the password given on its input (never on a command line, in a
/// file or in the log); `-k` so an earlier sudo of this program is never reused.
async fn as_root(sudo: &Path, line: &str, password: &str) -> Root {
    let child = tokio::process::Command::new(sudo)
        .args(["-S", "-k", "-p", "", "--", "/bin/sh", "-c", line])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn();
    let mut child = match child {
        Ok(c) => c,
        Err(e) => return Root::Failed(e.to_string()),
    };
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(format!("{password}\n").as_bytes()).await;
    }
    match tokio::time::timeout(INSTALL_TIMEOUT, child.wait_with_output()).await {
        Ok(Ok(o)) => root_outcome(o.status.success(), &String::from_utf8_lossy(&o.stderr)),
        Ok(Err(e)) => Root::Failed(e.to_string()),
        Err(_) => Root::Failed("timed out".to_owned()),
    }
}

/// What sudo's exit and its last words say.
fn root_outcome(ok: bool, stderr: &str) -> Root {
    if ok {
        return Root::Done;
    }
    let wrong = [
        "incorrect password",
        "Sorry, try again",
        "no password was provided",
    ];
    if wrong.iter().any(|w| stderr.contains(w)) {
        return Root::WrongPassword;
    }
    let last = stderr
        .lines()
        .rev()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("");
    Root::Failed(last.to_owned())
}

/// The data folder of this AnyBot, for the install log.
pub(crate) fn data_dir(db: &anybot_store::Db) -> PathBuf {
    anybot_tools::paths::data_dir(db)
}

#[cfg(test)]
#[path = "needs_here_tests.rs"]
mod tests;
