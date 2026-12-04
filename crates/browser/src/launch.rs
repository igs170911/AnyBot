//! Starts the browser with its own profile folder and finds out where it listens.

use std::path::Path;
use std::time::Duration;

use tokio::process::{Child, Command};

use crate::error::{Error, Result};

/// How long the browser has to say where it listens.
const START_WAIT: Duration = Duration::from_secs(20);

/// The command-line switches: private profile, no first-run noise, debugging port picked by the system.
fn switches(user_data_dir: &Path, no_sandbox: bool) -> Vec<String> {
    let mut v = vec![
        "--headless=new".to_owned(),
        "--remote-debugging-port=0".to_owned(),
        format!("--user-data-dir={}", user_data_dir.display()),
        "--no-first-run".to_owned(),
        "--no-default-browser-check".to_owned(),
        "--disable-background-networking".to_owned(),
        "--disable-sync".to_owned(),
        "--password-store=basic".to_owned(),
        "--use-mock-keychain".to_owned(),
        "--disable-dev-shm-usage".to_owned(),
    ];
    if no_sandbox {
        v.push("--no-sandbox".to_owned());
    }
    v.push("about:blank".to_owned());
    v
}

/// Whether this process runs as root (the browser's own sandbox cannot start then).
fn is_root() -> bool {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find_map(|l| l.strip_prefix("Uid:").map(str::to_owned))
        })
        .is_some_and(|l| l.split_whitespace().next() == Some("0"))
}

/// A started browser: its process and the `ws://` address of its DevTools.
#[derive(Debug)]
pub struct Launched {
    /// The process; it ends when this is dropped.
    pub child: Child,
    /// Where DevTools listens.
    pub ws_url: String,
}

/// The address from the `DevToolsActivePort` file: a port line, then a path line.
fn parse_port_file(text: &str) -> Option<String> {
    let mut lines = text.lines();
    let port: u16 = lines.next()?.trim().parse().ok()?;
    let path = lines.next()?.trim();
    (!path.is_empty()).then(|| format!("ws://127.0.0.1:{port}{path}"))
}

/// Start `exe` on the profile folder `user_data_dir` (made if missing).
pub async fn launch(exe: &Path, user_data_dir: &Path) -> Result<Launched> {
    tokio::fs::create_dir_all(user_data_dir)
        .await
        .map_err(|e| Error::Launch(e.to_string()))?;
    let port_file = user_data_dir.join("DevToolsActivePort");
    let _ = tokio::fs::remove_file(&port_file).await;
    let mut child = Command::new(exe)
        .args(switches(user_data_dir, is_root()))
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true)
        // its own group, so one signal reaches the renderers too
        .process_group(0)
        .spawn()
        .map_err(|e| Error::Launch(e.to_string()))?;
    let deadline = tokio::time::Instant::now() + START_WAIT;
    loop {
        if let Ok(text) = tokio::fs::read_to_string(&port_file).await
            && let Some(ws_url) = parse_port_file(&text)
        {
            return Ok(Launched { child, ws_url });
        }
        if let Ok(Some(status)) = child.try_wait() {
            return Err(Error::Launch(format!("exited at once ({status})")));
        }
        if tokio::time::Instant::now() >= deadline {
            return Err(Error::Launch("did not start in time".into()));
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_port_file_gives_the_websocket_address() {
        assert_eq!(
            parse_port_file("38689\n/devtools/browser/abc\n").as_deref(),
            Some("ws://127.0.0.1:38689/devtools/browser/abc")
        );
        assert_eq!(parse_port_file("38689\n"), None);
        assert_eq!(parse_port_file("x\n/y"), None);
    }

    #[test]
    fn the_profile_folder_is_private_and_the_port_is_picked_by_the_system() {
        let v = switches(Path::new("/p/1"), false);
        assert!(v.contains(&"--user-data-dir=/p/1".to_owned()));
        assert!(v.contains(&"--remote-debugging-port=0".to_owned()));
        assert!(!v.contains(&"--no-sandbox".to_owned()));
        assert!(switches(Path::new("/p"), true).contains(&"--no-sandbox".to_owned()));
    }

    // FR-mach-23: no desktop is needed, the browser always runs headless
    #[test]
    fn the_browser_always_runs_headless_so_a_machine_with_no_desktop_can_use_it() {
        assert!(switches(Path::new("/p"), false).contains(&"--headless=new".to_owned()));
    }

    #[tokio::test]
    async fn a_program_that_exits_at_once_is_a_launch_error() {
        let dir =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/browser-tests/launch-exit");
        let truth = ["/usr/bin/true", "/bin/true"]
            .into_iter()
            .map(Path::new)
            .find(|p| p.is_file())
            .unwrap();
        let e = launch(truth, &dir).await.unwrap_err();
        assert!(e.to_string().contains("exited"), "{e}");
    }
}
