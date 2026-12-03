//! Finds the Chromium-family browser installed on this machine (FR-br-1).

use std::path::{Path, PathBuf};

/// Programs looked for, best first: Chromium, Chrome, Edge.
const NAMES: &[&str] = &[
    "chromium",
    "chromium-browser",
    "google-chrome",
    "google-chrome-stable",
    "chrome",
    "microsoft-edge",
    "microsoft-edge-stable",
];

/// Folders programs live in; no environment variable is read, so these are the usual places.
const DIRS: &[&str] = &[
    "/usr/bin",
    "/usr/local/bin",
    "/bin",
    "/snap/bin",
    "/opt/homebrew/bin",
    "/opt/google/chrome",
    "/opt/microsoft/msedge",
];

/// Full paths of the browsers on a Mac.
const MAC: &[&str] = &[
    "/Applications/Chromium.app/Contents/MacOS/Chromium",
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
];

fn is_program(p: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

/// The first browser found in `dirs` (by [`NAMES`] order), then in `mac`.
pub fn find_in(dirs: &[PathBuf], mac: &[PathBuf]) -> Option<PathBuf> {
    NAMES
        .iter()
        .flat_map(|n| dirs.iter().map(move |d| d.join(n)))
        .chain(mac.iter().cloned())
        .find(|p| is_program(p))
}

/// The browser to start, if this machine has one.
pub fn find_browser() -> Option<PathBuf> {
    let mut dirs: Vec<PathBuf> = DIRS.iter().map(PathBuf::from).collect();
    if let Some(home) = std::env::home_dir() {
        dirs.push(home.join(".local/bin"));
    }
    let mac: Vec<PathBuf> = MAC.iter().map(PathBuf::from).collect();
    find_in(&dirs, &mac)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn program(dir: &Path, name: &str, mode: u32) {
        let p = dir.join(name);
        std::fs::write(&p, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(mode)).unwrap();
    }

    fn temp(name: &str) -> PathBuf {
        let d = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/browser-tests")
            .join(format!("find-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    // FR-br-1
    #[test]
    fn chromium_comes_before_chrome_and_edge() {
        let d = temp("order");
        program(&d, "microsoft-edge", 0o755);
        program(&d, "google-chrome", 0o755);
        assert_eq!(
            find_in(std::slice::from_ref(&d), &[]),
            Some(d.join("google-chrome"))
        );
        program(&d, "chromium", 0o755);
        assert_eq!(
            find_in(std::slice::from_ref(&d), &[]),
            Some(d.join("chromium"))
        );
    }

    // FR-br-1
    #[test]
    fn a_file_that_is_not_executable_or_missing_is_not_a_browser() {
        let d = temp("none");
        program(&d, "chromium", 0o644);
        assert_eq!(find_in(std::slice::from_ref(&d), &[]), None);
        assert_eq!(find_in(&[d.join("nope")], &[d.join("Chromium.app")]), None);
    }

    #[test]
    fn a_mac_app_is_found_when_no_program_is_on_the_usual_paths() {
        let d = temp("mac");
        program(&d, "Chromium", 0o755);
        assert_eq!(
            find_in(&[], &[d.join("Chromium")]),
            Some(d.join("Chromium"))
        );
    }
}
