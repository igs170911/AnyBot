//! Checks this computer against the list of what AnyBot needs (FR-set-32,
//! FR-set-34): the one place that looks for the browser, LibreOffice, fonts and
//! Python, for the startup check, the 「這台電腦」 card, a hand's report and the
//! tools that start those programs.

use std::path::{Path, PathBuf};
use std::process::Command;

use anybot_core::needs::{
    BWRAP, DESK_WM, FIREFOX, Find, MANAGERS, NODE_DIR, NeedDef, PYTHON_DIR, SAFARI_DRIVER,
    WINDOWS_BROWSER, need, needs_for,
};
use serde::{Deserialize, Serialize};

/// Where to look: the root the system paths are under (`/`, or a test's fake
/// one), the home folder, the system and whether it has a desktop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Probe {
    pub root: PathBuf,
    pub home: PathBuf,
    pub os: String,
    pub desktop: bool,
}

impl Probe {
    /// This computer.
    pub fn here(desktop: bool) -> Self {
        let home = std::env::home_dir().unwrap_or_default();
        // on Windows the drive the home folder is on
        let root = home.ancestors().last().filter(|_| cfg!(windows));
        Self {
            root: root.unwrap_or(Path::new("/")).to_path_buf(),
            home,
            os: std::env::consts::OS.to_owned(),
            desktop,
        }
    }

    /// A path of the list: `~/` is the home folder, the rest is under the root.
    fn at(&self, path: &str) -> PathBuf {
        match path.strip_prefix("~/") {
            Some(rest) => self.home.join(rest),
            None => self.root.join(path.trim_start_matches('/')),
        }
    }
}

/// How one need stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Ok,
    Missing,
    /// There, but older than AnyBot can use.
    Old,
}

/// One need on this computer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Found {
    pub id: String,
    pub state: State,
    /// The version when it was read (Python).
    #[serde(default)]
    pub version: String,
    /// Where it was found.
    #[serde(default)]
    pub at: String,
}

/// Everything on the list for this computer, and the package manager it has.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Report {
    pub items: Vec<Found>,
    /// `apt-get`, `brew`…; empty when none was found.
    #[serde(default)]
    pub manager: String,
}

impl Report {
    /// The codes of what is missing or too old.
    pub fn lacking(&self) -> Vec<&str> {
        self.items
            .iter()
            .filter(|f| f.state != State::Ok)
            .map(|f| f.id.as_str())
            .collect()
    }

    /// Put in the state of a need someone else knows (the screen tool's driver).
    pub fn set(&mut self, id: &str, state: State) {
        if let Some(f) = self.items.iter_mut().find(|f| f.id == id) {
            f.state = state;
        }
    }
}

#[cfg(not(unix))]
fn is_program(p: &Path) -> bool {
    p.is_file()
}

#[cfg(unix)]
fn is_program(p: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

/// The program of the need `id` (`browser`, `libreoffice`, `python`), best first, if this computer has one.
pub fn find_program(id: &str, probe: &Probe) -> Option<PathBuf> {
    if probe.os == "windows" && id == "browser" {
        return find_by(&WINDOWS_BROWSER, probe);
    }
    find_by(&need(id)?.find, probe)
}

/// Firefox, the system browser a Bot may use when there is no Chromium-family one.
pub fn find_firefox(probe: &Probe) -> Option<PathBuf> {
    find_by(&FIREFOX, probe)
}

/// The window manager a Bot's own desktop runs, when this computer has one.
pub fn find_desk_wm(probe: &Probe) -> Option<PathBuf> {
    find_by(&DESK_WM, probe)
}

/// Safari's WebDriver (a Mac has it built in).
pub fn find_safaridriver(probe: &Probe) -> Option<PathBuf> {
    find_by(&SAFARI_DRIVER, probe)
}

/// A program looked for by `find` (a need's, or one of the system browsers'), best first.
pub fn find_by(find: &Find, probe: &Probe) -> Option<PathBuf> {
    let (names, dirs, mac): (&[&str], &[&str], &[&str]) = match *find {
        Find::Program { names, dirs, mac } => (names, dirs, mac),
        Find::Python { names, dirs, .. } => (names, dirs, &[]),
        _ => return None,
    };
    names
        .iter()
        .flat_map(|n| dirs.iter().map(move |d| probe.at(&format!("{d}/{n}"))))
        .chain(mac.iter().map(|m| probe.at(m)))
        .find(|p| is_program(p))
}

/// Whether a file whose name holds one of `words` is under `dir` (a few levels deep).
fn font_in(dir: &Path, words: &[&str], depth: u32) -> bool {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return false;
    };
    entries.flatten().any(|e| {
        let path = e.path();
        if path.is_dir() {
            depth > 0 && font_in(&path, words, depth - 1)
        } else {
            let name = e.file_name().to_string_lossy().into_owned();
            words.iter().any(|w| name.contains(w))
        }
    })
}

/// The version of a Python that can make a virtual environment, as `3.12.1`.
fn python_version(exe: &Path) -> Option<String> {
    let out = Command::new(exe)
        .args([
            "-c",
            "import ensurepip, sys; print('%d.%d.%d' % sys.version_info[:3])",
        ])
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
        .filter(|v| !v.is_empty())
}

/// Whether bubblewrap is here and can make its sandbox as this person (a new
/// network and user namespace), the way the external agents start their
/// commands: Ubuntu's AppArmor refuses it until a rule allows `bwrap`.
pub fn sandbox_works(probe: &Probe) -> bool {
    let Some(bwrap) = find_by(&BWRAP, probe) else {
        return false;
    };
    Command::new(bwrap)
        .args(["--unshare-net", "--ro-bind", "/", "/", "true"])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

fn at_least(version: &str, (major, minor): (u32, u32)) -> bool {
    let mut parts = version.split('.').map(|p| p.parse::<u32>().unwrap_or(0));
    let got = (parts.next().unwrap_or(0), parts.next().unwrap_or(0));
    got >= (major, minor)
}

/// The folder the skills' Python packages are in (FR-set-33).
pub fn python_lib_dir(home: &Path) -> PathBuf {
    home.join(PYTHON_DIR).join("lib")
}

fn found(id: &str, state: State, at: Option<&Path>) -> Found {
    Found {
        id: id.to_owned(),
        state,
        version: String::new(),
        at: at.map(|p| p.display().to_string()).unwrap_or_default(),
    }
}

/// The version `node` tells, as `24.1.0`.
fn node_version(exe: &Path) -> Option<String> {
    let out = Command::new(exe).arg("--version").output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    text.strip_prefix('v')
        .filter(|_| out.status.success())
        .map(str::to_owned)
}

/// The first Node.js new enough that has its `npx`; else what to tell (too old, or none).
/// The PATH's own is looked at too (nvm and the like), but not for a test's fake computer. On Windows the only
/// folder is AnyBot's own, where the program is not in a `bin`.
fn check_node(id: &str, dirs: &[&str], min: u32, probe: &Probe) -> Found {
    let on_path =
        (std::env::home_dir().as_ref() == Some(&probe.home)).then(|| PathBuf::from("node"));
    let own = probe.home.join(NODE_DIR);
    let windows = (probe.os == "windows").then(|| own.join("node.exe"));
    let mut old = None;
    for exe in dirs
        .iter()
        .map(|d| probe.at(&format!("{d}/node")))
        .filter(|p| is_program(p) && is_program(&p.with_file_name("npx")))
        .chain(windows.filter(|p| is_program(p)))
        .chain(on_path)
    {
        let Some(version) = node_version(&exe) else {
            continue;
        };
        let good = at_least(&version, (min, 0));
        let one = Found {
            version,
            ..found(id, if good { State::Ok } else { State::Old }, Some(&exe))
        };
        if good {
            return one;
        }
        old.get_or_insert(one);
    }
    old.unwrap_or_else(|| found(id, State::Missing, None))
}

fn check_one(n: &NeedDef, probe: &Probe) -> Found {
    let ok = |b: bool| if b { State::Ok } else { State::Missing };
    match n.find {
        Find::Program { .. } => {
            let p = find_program(n.id, probe);
            found(n.id, ok(p.is_some()), p.as_deref())
        }
        Find::Font { words, dirs } => {
            let here = dirs.iter().any(|d| font_in(&probe.at(d), words, 4));
            found(n.id, ok(here), None)
        }
        Find::Python { min, .. } => {
            let Some(exe) = find_program(n.id, probe) else {
                return found(n.id, State::Missing, None);
            };
            match python_version(&exe) {
                // a Python without `ensurepip` (Debian without python3-venv) cannot make the environment
                None => found(n.id, State::Missing, Some(&exe)),
                Some(v) => Found {
                    state: if at_least(&v, min) {
                        State::Ok
                    } else {
                        State::Old
                    },
                    version: v,
                    ..found(n.id, State::Ok, Some(&exe))
                },
            }
        }
        Find::Node { dirs, min } => check_node(n.id, dirs, min, probe),
        Find::PythonLibs { modules, .. } => {
            let dir = python_lib_dir(&probe.home);
            let here = modules.iter().all(|m| dir.join(m).is_dir());
            found(n.id, ok(here), Some(&dir))
        }
        // the server puts in what the screen tool says about its driver
        Find::Bundled => found(n.id, State::Ok, None),
        Find::Sandbox => {
            let at = find_by(&BWRAP, probe);
            found(n.id, ok(sandbox_works(probe)), at.as_deref())
        }
    }
}

/// The package manager this computer has, the first of the list found.
pub fn manager(probe: &Probe) -> Option<&'static str> {
    let dirs = ["/usr/bin", "/usr/local/bin", "/bin", "/opt/homebrew/bin"];
    MANAGERS.iter().copied().find(|m| {
        (*m != "brew" || probe.os == "macos")
            && dirs
                .iter()
                .any(|d| is_program(&probe.at(&format!("{d}/{m}"))))
    })
}

/// Check everything on the list for this computer.
pub fn check(probe: &Probe) -> Report {
    Report {
        items: needs_for(&probe.os, probe.desktop)
            .map(|n| check_one(n, probe))
            .collect(),
        manager: manager(probe).unwrap_or_default().to_owned(),
    }
}

#[cfg(unix)]
#[cfg(test)]
#[path = "needs_tests.rs"]
mod tests;
