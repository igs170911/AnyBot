//! Finding the desktop when the program was not started from it (#514): a server begun from a service, ssh or an
//! agent's shell has no `WAYLAND_DISPLAY`, `DISPLAY` or `XDG_RUNTIME_DIR`, yet the person's desktop is running. Its
//! sockets are in well-known places, so they are looked for there, and the variables that would have said so are
//! handed to the programs started for the screen (the driver, `hyprctl`).

use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

/// The runtime folder of the user this program runs as (`/run/user/<uid>`), when there is one.
pub fn runtime_dir() -> Option<PathBuf> {
    let uid = std::fs::metadata("/proc/self").ok()?.uid();
    let dir = PathBuf::from(format!("/run/user/{uid}"));
    dir.is_dir().then_some(dir)
}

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

/// The Wayland sockets in a runtime folder (`wayland-0`, `wayland-1`…), not their `.lock` files.
pub fn wayland_sockets(runtime: &Path) -> Vec<String> {
    names_in(runtime, |n| {
        n.starts_with("wayland-") && !n.ends_with(".lock")
    })
}

/// The X displays that have a socket in `x11` (`:0`, `:1`…).
pub fn x_displays(x11: &Path) -> Vec<String> {
    names_in(x11, |n| {
        n.strip_prefix('X')
            .is_some_and(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()))
    })
    .into_iter()
    .map(|n| format!(":{}", &n[1..]))
    .collect()
}

/// Of several desktops, the one someone used last: the smallest idle time; a desktop that cannot tell
/// comes after every one that can, and among those the first is kept.
pub fn most_recently_used(idle: &[Option<u32>]) -> Option<usize> {
    (0..idle.len()).min_by_key(|&i| (idle[i].is_none(), idle[i].unwrap_or(u32::MAX)))
}

/// The session bus of the desktop on X display `display` (`:3`): the one most of this user's programs on that display
/// were started with, read from `/proc`. Programs the driver starts there need it (one that runs once per session
/// would otherwise hand its window to the copy in another desktop), and so does finding its accessibility bus.
pub fn session_bus_of(display: &str) -> Option<String> {
    let uid = std::fs::metadata("/proc/self").ok()?.uid();
    let envs = std::fs::read_dir("/proc")
        .ok()?
        .flatten()
        .filter(|e| e.metadata().is_ok_and(|m| m.uid() == uid))
        .filter_map(|e| std::fs::read(e.path().join("environ")).ok());
    bus_among(envs, display)
}

/// Of process environments `envs` (`NAME=value` separated by NUL), the session bus most of those on `display` have.
fn bus_among(envs: impl Iterator<Item = Vec<u8>>, display: &str) -> Option<String> {
    let mut count: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for env in envs {
        let mut on = false;
        let mut bus = None;
        for var in env.split(|b| *b == 0) {
            let var = String::from_utf8_lossy(var);
            if let Some(d) = var.strip_prefix("DISPLAY=") {
                on = d == display;
            } else if let Some(b) = var.strip_prefix("DBUS_SESSION_BUS_ADDRESS=") {
                bus = Some(b.to_owned());
            }
        }
        if on && let Some(b) = bus {
            *count.entry(b).or_default() += 1;
        }
    }
    count
        .into_iter()
        .max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(&a.0)))
        .map(|(b, _)| b)
}

/// The one running Hyprland of a runtime folder (the name `hyprctl` needs to find it), when there is exactly one.
pub fn hyprland_signature(runtime: &Path) -> Option<String> {
    let mut found = names_in(&runtime.join("hypr"), |n| !n.starts_with('.'));
    (found.len() == 1).then(|| found.remove(0))
}

/// What `hyprctl -j <what>` answers, with `env` saying which desktop; `None` without a Hyprland that answers.
pub fn hyprctl_json(env: &[(String, String)], what: &str) -> Option<serde_json::Value> {
    let out = std::process::Command::new("hyprctl")
        .args(["-j", what])
        .envs(env.iter().map(|(k, v)| (k, v)))
        .output()
        .ok()
        .filter(|o| o.status.success())?;
    serde_json::from_slice(&out.stdout).ok()
}

/// Where X sockets are.
pub const X11_DIR: &str = "/tmp/.X11-unix";

/// The variables for a driver to see the Wayland desktop with `socket`, and the X display next to it.
pub fn wayland_env(runtime: &Path, socket: &str) -> Vec<(String, String)> {
    let mut env = vec![
        ("XDG_RUNTIME_DIR".to_owned(), runtime.display().to_string()),
        ("WAYLAND_DISPLAY".to_owned(), socket.to_owned()),
    ];
    if let Some(d) = x_displays(Path::new(X11_DIR)).into_iter().next() {
        env.push(("DISPLAY".to_owned(), d));
    }
    if let Some(sig) = hyprland_signature(runtime) {
        env.push(("HYPRLAND_INSTANCE_SIGNATURE".to_owned(), sig));
    }
    env
}

#[cfg(test)]
mod tests {

    #[test]
    fn the_session_bus_of_a_display_is_the_one_most_of_its_programs_have() {
        let env = |d: &str, b: &str| {
            format!("HOME=/h\0DISPLAY={d}\0DBUS_SESSION_BUS_ADDRESS={b}\0").into_bytes()
        };
        let envs = vec![
            env(":3", "unix:path=/tmp/dbus-vnc"),
            env(":3", "unix:path=/tmp/dbus-vnc"),
            env(":3", "unix:path=/run/user/1000/bus"),
            env(":0", "unix:path=/run/user/1000/bus"),
            env(":0", "unix:path=/run/user/1000/bus"),
            b"DISPLAY=:3\0".to_vec(),
        ];
        assert_eq!(
            bus_among(envs.clone().into_iter(), ":3"),
            Some("unix:path=/tmp/dbus-vnc".to_owned())
        );
        assert_eq!(bus_among(envs.into_iter(), ":9"), None);
    }
    use super::*;

    #[test]
    fn the_desktop_used_last_is_picked() {
        // the VNC desktop the person types in, beside an Xvfb nobody touches
        assert_eq!(most_recently_used(&[Some(3_600_000), Some(1_200)]), Some(1));
        assert_eq!(most_recently_used(&[None, Some(90_000)]), Some(1));
        assert_eq!(most_recently_used(&[None, None]), Some(0));
        assert_eq!(most_recently_used(&[Some(5), Some(5)]), Some(0));
        assert_eq!(most_recently_used(&[]), None);
    }

    fn folder(name: &str, files: &[&str]) -> PathBuf {
        let dir = anybot_store::scratch::path("screen-tests", name);
        let _ = std::fs::create_dir_all(&dir);
        for f in files {
            let _ = std::fs::create_dir_all(dir.join(f));
        }
        dir
    }

    #[test]
    fn wayland_sockets_are_found_without_their_lock_files() {
        let d = folder(
            "locate-wl",
            &["wayland-1", "wayland-1.lock", "bus", "wayland-0"],
        );
        assert_eq!(wayland_sockets(&d), ["wayland-0", "wayland-1"]);
    }

    #[test]
    fn x_displays_are_the_numbered_sockets() {
        let d = folder("locate-x", &["X0", "X11", "Xauth", "X"]);
        assert_eq!(x_displays(&d), [":0", ":11"]);
    }

    #[test]
    fn hyprctl_without_a_hyprland_to_ask_answers_nothing() {
        let nowhere = vec![
            (
                "HYPRLAND_INSTANCE_SIGNATURE".to_owned(),
                "none-such".to_owned(),
            ),
            ("XDG_RUNTIME_DIR".to_owned(), "/nonexistent".to_owned()),
        ];
        assert_eq!(hyprctl_json(&nowhere, "activewindow"), None);
    }

    #[test]
    fn a_hyprland_is_named_only_when_there_is_exactly_one() {
        let one = folder("locate-hypr1", &["hypr/abc_1"]);
        assert_eq!(hyprland_signature(&one).as_deref(), Some("abc_1"));
        let two = folder("locate-hypr2", &["hypr/a", "hypr/b"]);
        assert_eq!(hyprland_signature(&two), None);
        assert_eq!(hyprland_signature(&folder("locate-hypr0", &[])), None);
    }

    #[test]
    fn the_driver_is_told_where_the_wayland_desktop_is() {
        let d = folder("locate-env", &[]);
        let env = wayland_env(&d, "wayland-3");
        assert!(env.contains(&("WAYLAND_DISPLAY".to_owned(), "wayland-3".to_owned())));
        assert!(env.iter().any(|(k, _)| k == "XDG_RUNTIME_DIR"));
    }

    #[test]
    fn the_runtime_folder_is_the_one_of_this_user_when_it_exists() {
        let uid = std::fs::metadata("/proc/self")
            .map(|m| m.uid())
            .unwrap_or(0);
        let expected = PathBuf::from(format!("/run/user/{uid}"));
        assert_eq!(runtime_dir(), expected.is_dir().then_some(expected));
    }

    #[test]
    fn the_session_bus_is_read_from_the_programs_running_on_the_display() {
        // a display number no desktop has, so only the program started here is on it
        let display = format!(":{}", 40_000 + std::process::id() % 20_000);
        assert_eq!(session_bus_of(&display), None);
        let child = std::process::Command::new("sleep")
            .arg("30")
            .env("DISPLAY", &display)
            .env(
                "DBUS_SESSION_BUS_ADDRESS",
                "unix:path=/nonexistent/locate-bus",
            )
            .spawn();
        let mut child = child.unwrap();
        let found = session_bus_of(&display);
        let _ = child.kill();
        let _ = child.wait();
        assert_eq!(found.as_deref(), Some("unix:path=/nonexistent/locate-bus"));
    }

    #[test]
    fn the_driver_is_told_which_hyprland_runs_the_desktop() {
        let d = folder("locate-env-hypr", &["hypr/sig_7"]);
        let env = wayland_env(&d, "wayland-1");
        assert!(env.contains(&("HYPRLAND_INSTANCE_SIGNATURE".to_owned(), "sig_7".to_owned())));
    }
}
