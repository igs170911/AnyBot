//! Starts the browser with its own profile folder and finds out where it listens.
//!
//! The browser is an ordinary windowed Chromium whose windows the person does not see (#532): on Linux
//! on Chromium's built-in virtual screen (`--ozone-platform=headless`, without `--headless`), so it
//! never shows on the person's desktop and needs no desktop at all; on a Mac moved off the edge of the
//! screen as soon as each window opens (`Instance`), still drawing (a Mac has no screen of its own to put
//! it on, and a headless browser says "HeadlessChrome" and is turned away by many sites).
//! Where that cannot start it falls back to headless mode and says why, as what it is (#532: nothing
//! about the browser is disguised, its `User-Agent` included).

mod caches;

use std::path::Path;
use std::time::Duration;

use tokio::process::{Child, Command};

use crate::error::{Error, Result};

/// How long the browser has to say where it listens.
const START_WAIT: Duration = Duration::from_secs(20);

/// Why the browser runs headless instead of on its own screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeadlessWhy {
    /// The browser did not start with windows.
    NoScreen,
}

impl HeadlessWhy {
    /// The reason's code, for the manage page.
    pub fn code(self) -> &'static str {
        match self {
            Self::NoScreen => "no_screen",
        }
    }
}

/// Why the browser refused to start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartBlocked {
    /// The OS blocks user-namespace sandboxes for a downloaded browser (Ubuntu 23.10+).
    Userns,
}

impl StartBlocked {
    /// The reason's code, for the manage page.
    pub fn code(self) -> &'static str {
        match self {
            Self::Userns => "userns_blocked",
        }
    }
}

/// Where the browser's windows are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Display {
    /// Ordinary windows the person does not see: on a screen of the browser's own (Linux), off the screen's edge (a Mac).
    Own,
    /// No windows at all.
    Headless(HeadlessWhy),
}

/// The size of the browser's windows.
const WINDOW: &str = "1280,900";

/// The command-line switches: private profile, no first-run noise, debugging port picked by the system.
fn switches(user_data_dir: &Path, no_sandbox: bool, display: Display) -> Vec<String> {
    let mut v = match display {
        Display::Own => own_screen(),
        Display::Headless(_) => vec!["--headless=new".to_owned()],
    };
    v.extend([
        "--remote-debugging-port=0".to_owned(),
        format!("--user-data-dir={}", user_data_dir.display()),
        "--no-first-run".to_owned(),
        "--no-default-browser-check".to_owned(),
        "--disable-background-networking".to_owned(),
        "--disable-sync".to_owned(),
        "--password-store=basic".to_owned(),
        "--use-mock-keychain".to_owned(),
        "--disable-dev-shm-usage".to_owned(),
        // the page cache of a Bot's browser grew to hundreds of MB; logins live elsewhere
        format!("--disk-cache-size={}", caches::CACHE_BYTES),
    ]);
    if no_sandbox {
        v.push("--no-sandbox".to_owned());
    }
    v.push("about:blank".to_owned());
    v
}

/// Linux: the windowed browser draws on a screen in memory, in software like headless mode does.
#[cfg(not(any(target_os = "macos", windows)))]
fn own_screen() -> Vec<String> {
    /// The size of the browser's own screen.
    const SCREEN: &str = "1920,1080";
    vec![
        "--ozone-platform=headless".to_owned(),
        format!("--ozone-override-screen-size={SCREEN}"),
        format!("--window-size={WINDOW}"),
        "--use-angle=swiftshader".to_owned(),
    ]
}

/// A Mac or Windows: windows as far off the screen as the system lets them be, and pages that go on drawing and running while
/// their window is out of sight.
#[cfg(any(target_os = "macos", windows))]
fn own_screen() -> Vec<String> {
    vec![
        "--window-position=-10000,-10000".to_owned(),
        format!("--window-size={WINDOW}"),
        "--disable-backgrounding-occluded-windows".to_owned(),
        "--disable-renderer-backgrounding".to_owned(),
        "--disable-background-timer-throttling".to_owned(),
    ]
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

/// A started browser: its process, the `ws://` address of its DevTools, and where its windows are.
#[derive(Debug)]
pub struct Launched {
    /// The process; it ends when this is dropped.
    pub child: Child,
    /// Where DevTools listens.
    pub ws_url: String,
    /// Where its windows are.
    pub display: Display,
}

/// The address from the `DevToolsActivePort` file: a port line, then a path line.
pub(crate) fn parse_port_file(text: &str) -> Option<String> {
    let mut lines = text.lines();
    let port: u16 = lines.next()?.trim().parse().ok()?;
    let path = lines.next()?.trim();
    (!path.is_empty()).then(|| format!("ws://127.0.0.1:{port}{path}"))
}

/// Ubuntu 23.10 and later: 1 means a program without an AppArmor profile may not open user namespaces.
const USERNS_SYSCTL: &str = "/proc/sys/kernel/apparmor_restrict_unprivileged_userns";

/// Whether a browser that exited at once did so because the system refuses its sandbox: the restriction
/// is on (`sysctl` is the file's text) and the browser is not an installed one (those have their own
/// AppArmor profile), so the sandbox cannot start. The sandbox is never turned off to get around it.
fn userns_blocked(exe: &Path, sysctl: Option<&str>, aborted: bool) -> bool {
    let installed = ["/usr", "/opt", "/snap"]
        .into_iter()
        .any(|root| exe.starts_with(root));
    aborted && sysctl.is_some_and(|v| v.trim() == "1") && !installed
}

/// Whether the browser died of SIGABRT, which is how Chromium ends when its sandbox cannot start.
#[cfg(unix)]
fn aborted(status: std::process::ExitStatus) -> bool {
    std::os::unix::process::ExitStatusExt::signal(&status) == Some(6)
}

/// Only Linux has that sandbox.
#[cfg(not(unix))]
fn aborted(_status: std::process::ExitStatus) -> bool {
    false
}

/// Start `exe` on the profile folder `user_data_dir` (made if missing): on its own screen, or
/// headless when that cannot start.
pub async fn launch(exe: &Path, user_data_dir: &Path) -> Result<Launched> {
    match launch_on(exe, user_data_dir, Display::Own).await {
        // headless fails the same way: keep the real reason
        Err(Error::UsernsBlocked) => Err(Error::UsernsBlocked),
        // the reason is told on the manage page (`Display`)
        Err(_) => launch_on(exe, user_data_dir, Display::Headless(HeadlessWhy::NoScreen)).await,
        done => done,
    }
}

/// Start `exe` on `user_data_dir` with its windows on `display`.
async fn launch_on(exe: &Path, user_data_dir: &Path, display: Display) -> Result<Launched> {
    tokio::fs::create_dir_all(user_data_dir)
        .await
        .map_err(|e| Error::Launch(e.to_string()))?;
    let port_file = user_data_dir.join("DevToolsActivePort");
    let _ = tokio::fs::remove_file(&port_file).await;
    let profile = user_data_dir.to_path_buf();
    let _ = tokio::task::spawn_blocking(move || caches::trim(&profile)).await;
    let mut cmd = Command::new(exe);
    cmd.args(switches(user_data_dir, is_root(), display))
        // the person's desktop is not the browser's: it never opens a window there
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true);
    // its own group, so one signal reaches the renderers too
    anybot_tools::group::own(&mut cmd);
    let mut child = cmd.spawn().map_err(|e| Error::Launch(e.to_string()))?;
    let deadline = tokio::time::Instant::now() + START_WAIT;
    loop {
        if let Ok(text) = tokio::fs::read_to_string(&port_file).await
            && let Some(ws_url) = parse_port_file(&text)
        {
            return Ok(Launched {
                child,
                ws_url,
                display,
            });
        }
        if let Ok(Some(status)) = child.try_wait() {
            let sysctl = std::fs::read_to_string(USERNS_SYSCTL).ok();
            if userns_blocked(exe, sysctl.as_deref(), aborted(status)) {
                return Err(Error::UsernsBlocked);
            }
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
        let v = switches(Path::new("/p/1"), false, Display::Own);
        assert!(v.contains(&"--user-data-dir=/p/1".to_owned()));
        assert!(v.contains(&"--remote-debugging-port=0".to_owned()));
        assert!(!v.contains(&"--no-sandbox".to_owned()));
        assert!(switches(Path::new("/p"), true, Display::Own).contains(&"--no-sandbox".to_owned()));
    }

    // FR-mach-23: no desktop is needed: the browser's own screen is in memory, and headless is the fallback
    #[test]
    fn the_browser_has_windows_on_its_own_screen_and_headless_only_as_a_fallback() {
        let own = switches(Path::new("/p"), false, Display::Own);
        assert_eq!(
            own.contains(&"--ozone-platform=headless".to_owned()),
            !cfg!(target_os = "macos")
        );
        assert!(!own.iter().any(|s| s.starts_with("--headless")), "{own:?}");
        let flat = switches(
            Path::new("/p"),
            false,
            Display::Headless(HeadlessWhy::NoScreen),
        );
        assert!(flat.contains(&"--headless=new".to_owned()));
        assert!(!flat.iter().any(|s| s.starts_with("--ozone")), "{flat:?}");
    }

    // #532: nothing is disguised
    #[test]
    fn nothing_about_the_browser_is_disguised() {
        for d in [Display::Own, Display::Headless(HeadlessWhy::NoScreen)] {
            let v = switches(Path::new("/p"), false, d).join(" ");
            for hidden in ["user-agent", "AutomationControlled", "enable-automation"] {
                assert!(!v.contains(hidden), "{v}");
            }
        }
    }

    #[test]
    fn a_mac_has_ordinary_windows_too_that_go_on_drawing_out_of_sight() {
        let own = switches(Path::new("/p"), false, Display::Own);
        assert!(!own.iter().any(|s| s.starts_with("--headless")), "{own:?}");
        if cfg!(target_os = "macos") {
            assert!(own.contains(&"--disable-backgrounding-occluded-windows".to_owned()));
        }
        assert_eq!(HeadlessWhy::NoScreen.code(), "no_screen");
    }

    #[test]
    fn a_downloaded_browser_is_blocked_only_when_the_system_restricts_namespaces() {
        let mine = Path::new("/home/u/.local/share/anybot/browsers/1/chrome");
        assert!(userns_blocked(mine, Some("1\n"), true));
        assert!(
            !userns_blocked(mine, Some("1\n"), false),
            "a plain exit is not the sandbox"
        );
        assert!(!userns_blocked(mine, Some("0\n"), true));
        assert!(!userns_blocked(mine, None, true));
        for sys in [
            "/usr/bin/chromium",
            "/opt/google/chrome/chrome",
            "/snap/bin/chromium",
        ] {
            assert!(!userns_blocked(Path::new(sys), Some("1\n"), true), "{sys}");
        }
    }

    #[tokio::test]
    async fn a_program_that_exits_at_once_is_a_launch_error() {
        let dir = anybot_store::scratch::path("browser-tests", "launch-exit");
        let truth = ["/usr/bin/true", "/bin/true"]
            .into_iter()
            .map(Path::new)
            .find(|p| p.is_file())
            .unwrap();
        let e = launch(truth, &dir).await.unwrap_err();
        assert!(e.to_string().contains("exited"), "{e}");
    }

    #[tokio::test]
    async fn a_browser_that_cannot_open_its_own_screen_starts_headless_and_says_why() {
        use std::os::unix::fs::PermissionsExt;
        let dir = anybot_store::scratch::path("browser-tests", "no-screen");
        std::fs::create_dir_all(&dir).unwrap();
        // a stand-in browser: no screen of its own, but headless it says where it listens
        let fake = dir.join("fake-browser");
        std::fs::write(
            &fake,
            "#!/bin/sh\nfor a; do case $a in --window-size=*) exit 1;; --user-data-dir=*) d=${a#*=};; esac; done\n\
             printf '9\\n/devtools/browser/x\\n' > \"$d/DevToolsActivePort\"\nexec sleep 30\n",
        )
        .unwrap();
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
        let got = launch(&fake, &dir.join("profile")).await.unwrap();
        assert_eq!(got.display, Display::Headless(HeadlessWhy::NoScreen));
        assert_eq!(got.ws_url, "ws://127.0.0.1:9/devtools/browser/x");
    }
}
