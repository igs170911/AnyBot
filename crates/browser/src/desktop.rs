//! Finding the person's own desktop, for opening the Bot's profile there in an ordinary window (#550).
//! A server started from a service, ssh or an agent's shell may not have the variables that name the
//! desktop, so its sockets are looked for where they always are; the variables go to the window's
//! program. A Mac's windows need no variables.

use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

/// Where X sockets are.
const X11_DIR: &str = "/tmp/.X11-unix";

/// The names in `dir` that `keep` takes, sorted.
fn names_in(dir: &Path, keep: impl Fn(&str) -> bool) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| keep(n))
        .collect();
    names.sort();
    names
}

/// The variables a program needs to open a window on the desktop that has a socket in `runtime`
/// (Wayland) or in `x11` (X); `None` when there is no desktop.
pub(crate) fn env_in(runtime: Option<&Path>, x11: &Path) -> Option<Vec<(String, String)>> {
    let x = names_in(x11, |n| {
        n.strip_prefix('X')
            .is_some_and(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()))
    })
    .into_iter()
    .next()
    .map(|n| ("DISPLAY".to_owned(), format!(":{}", &n[1..])));
    let wayland = runtime.and_then(|dir| {
        names_in(dir, |n| n.starts_with("wayland-") && !n.ends_with(".lock"))
            .into_iter()
            .next()
            .map(|socket| {
                vec![
                    ("XDG_RUNTIME_DIR".to_owned(), dir.display().to_string()),
                    ("WAYLAND_DISPLAY".to_owned(), socket),
                ]
            })
    });
    match (wayland, x) {
        (Some(mut w), x) => {
            w.extend(x);
            Some(w)
        }
        (None, Some(x)) => Some(vec![x]),
        (None, None) => None,
    }
}

/// The runtime folder of the user this program runs as (`/run/user/<uid>`), when there is one.
fn runtime_dir() -> Option<PathBuf> {
    let uid = std::fs::metadata("/proc/self").ok()?.uid();
    let dir = PathBuf::from(format!("/run/user/{uid}"));
    dir.is_dir().then_some(dir)
}

/// The variables for a window on this computer's desktop; `None` when it has none.
pub(crate) fn env() -> Option<Vec<(String, String)>> {
    if cfg!(target_os = "macos") {
        return Some(Vec::new());
    }
    env_in(runtime_dir().as_deref(), Path::new(X11_DIR))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str, files: &[&str]) -> PathBuf {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/browser-tests/desktop")
            .join(name);
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::create_dir_all(&dir);
        for f in files {
            let _ = std::fs::create_dir_all(dir.join(f));
        }
        dir
    }

    #[test]
    fn wayland_comes_first_with_the_x_display_next_to_it() {
        let run = folder("run", &["wayland-1", "wayland-1.lock", "bus"]);
        let x = folder("x", &["X0", "Xauth"]);
        let env = env_in(Some(&run), &x).unwrap_or_default();
        assert!(env.contains(&("WAYLAND_DISPLAY".to_owned(), "wayland-1".to_owned())));
        assert!(env.contains(&("DISPLAY".to_owned(), ":0".to_owned())));
        assert!(env.contains(&("XDG_RUNTIME_DIR".to_owned(), run.display().to_string())));
    }

    #[test]
    fn an_x_desktop_alone_is_a_desktop_and_none_is_none() {
        let empty = folder("empty", &[]);
        let x = folder("x-only", &["X1"]);
        assert_eq!(
            env_in(Some(&empty), &x),
            Some(vec![("DISPLAY".to_owned(), ":1".to_owned())])
        );
        assert_eq!(env_in(Some(&empty), &empty), None);
        assert_eq!(env_in(None, &empty), None);
    }
}
