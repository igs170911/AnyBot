//! The AnyBot on this computer: the host program that ships beside the shell,
//! started by the shell when nothing answers here yet, so the app works on its own.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use tauri::Url;

use crate::host::DEFAULT_PORT;
use crate::probe::{Probe, probe};

/// The host program's file name beside the shell's own.
#[cfg(not(windows))]
pub const HOST_EXE: &str = "anybot-host";
/// The host program's file name (Windows: with its extension).
#[cfg(windows)]
pub const HOST_EXE: &str = "anybot-host.exe";
/// How long a fresh host gets to start answering.
const START_WAIT: Duration = Duration::from_secs(30);
const STEP: Duration = Duration::from_millis(300);

#[cfg(windows)]
pub fn resume_hand(dir: &Path) -> std::io::Result<()> {
    use std::os::windows::process::CommandExt;
    if !dir.join("hand.json").is_file() {
        return Ok(());
    }
    let host = std::env::current_exe()?.with_file_name(HOST_EXE);
    Command::new(host)
        .arg("join")
        .arg("--data")
        .arg(dir)
        .creation_flags(0x0800_0000)
        .spawn()?;
    Ok(())
}

/// Where this computer's AnyBot answers.
pub fn here() -> Option<Url> {
    Url::parse(&format!("http://127.0.0.1:{DEFAULT_PORT}/")).ok()
}

/// The host program beside `shell_exe`, if it is there.
pub fn host_beside(shell_exe: &Path) -> Option<PathBuf> {
    let exe = shell_exe.parent()?.join(HOST_EXE);
    exe.is_file().then_some(exe)
}

/// The AnyBot at `at` if it answers; else start `exe` (detached: it keeps
/// running for the Bots' timers after the shell quits) and wait for it.
pub fn ensure(at: &Url, exe: Option<&Path>) -> Option<Url> {
    if let Probe::Ready(u) = probe(at) {
        return Some(u);
    }
    let exe = exe?;
    let mut cmd = Command::new(exe);
    // the host finds the programs the person's terminal does (Claude Code, Node.js…), not only the system's
    #[cfg(unix)]
    cmd.arg("__anybot_run");
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // Windows: the host is a console program; without this a black window would stay open beside the app
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    if let Err(e) = cmd.spawn() {
        eprintln!("anybot-desktop: cannot start {}: {e}", exe.display());
        return None;
    }
    wait_ready(at, START_WAIT)
}

/// Ask `at` until it is an AnyBot or `limit` has passed.
pub fn wait_ready(at: &Url, limit: Duration) -> Option<Url> {
    let until = Instant::now() + limit;
    loop {
        if let Probe::Ready(u) = probe(at) {
            return Some(u);
        }
        if Instant::now() >= until {
            return None;
        }
        std::thread::sleep(STEP);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{Fake, scratch};

    const STATE: &str = r#"{"password_set":false,"logged_in":false}"#;

    #[test]
    fn the_host_is_found_only_beside_the_shell() {
        let dir = scratch("local-beside");
        std::fs::create_dir_all(&dir).unwrap();
        let shell = dir.join("anybot-desktop");
        assert_eq!(host_beside(&shell), None);
        std::fs::write(dir.join(HOST_EXE), b"").unwrap();
        assert_eq!(host_beside(&shell), Some(dir.join(HOST_EXE)));
    }

    #[test]
    fn an_answering_anybot_is_used_without_starting_anything() {
        let fake = Fake::start(|_| (200, STATE.to_owned()));
        let missing = Path::new("/nonexistent/anybot-host");
        assert_eq!(ensure(&fake.url(), Some(missing)), Some(fake.url()));
    }

    #[test]
    fn with_nothing_answering_and_no_program_there_is_no_local_anybot() {
        let gone = Fake::closed_port();
        assert_eq!(ensure(&gone, None), None);
        assert_eq!(ensure(&gone, Some(Path::new("/nonexistent/x"))), None);
        assert_eq!(wait_ready(&gone, Duration::ZERO), None);
    }

    #[test]
    fn here_is_this_computer_on_the_default_port() {
        assert_eq!(here().unwrap().as_str(), "http://127.0.0.1:7700/");
    }
}
