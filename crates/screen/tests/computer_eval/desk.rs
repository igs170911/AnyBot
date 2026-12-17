//! The desktop around the evaluation: Hyprland's windows, and reading the tool's words.

use std::path::Path;

use serde_json::Value;

/// `hyprctl` for the running Hyprland, even from a shell that does not say which one it is.
pub fn hyprctl() -> std::process::Command {
    on_desktop("hyprctl")
}

/// A desktop program (`hyprctl`, `wl-paste`…) pointed at the running Hyprland and its Wayland socket, even from a
/// shell started outside the desktop (an agent's shell has no WAYLAND_DISPLAY, and `wl-paste` then reads nothing).
pub fn on_desktop(program: &str) -> std::process::Command {
    let mut c = std::process::Command::new(program);
    let uid =
        std::fs::metadata("/proc/self").map_or(0, |m| std::os::unix::fs::MetadataExt::uid(&m));
    let runtime = format!("/run/user/{uid}");
    let names = |dir: &str| -> Vec<String> {
        std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect()
    };
    if let [one] = names(&format!("{runtime}/hypr")).as_slice() {
        c.env("XDG_RUNTIME_DIR", &runtime)
            .env("HYPRLAND_INSTANCE_SIGNATURE", one);
    }
    let mut sockets: Vec<String> = names(&runtime)
        .into_iter()
        .filter(|n| n.starts_with("wayland-") && !n.ends_with(".lock"))
        .collect();
    sockets.sort();
    if let Some(first) = sockets.first() {
        c.env("XDG_RUNTIME_DIR", &runtime)
            .env("WAYLAND_DISPLAY", first);
    }
    c
}

/// What `xdotool` (when it is installed; nothing here depends on it) answers on this X11 desktop, one line each.
fn xdotool(args: &[&str]) -> Vec<String> {
    std::process::Command::new("xdotool")
        .args(args)
        .output()
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

fn x11_pid(window: &str) -> Option<i64> {
    xdotool(&["getwindowpid", window])
        .first()?
        .trim()
        .parse()
        .ok()
}

/// The process of the window in front now (Hyprland; else the active window of an X11 desktop).
pub fn front_pid() -> Option<i64> {
    let from_hypr = hyprctl()
        .args(["-j", "activewindow"])
        .output()
        .ok()
        .and_then(|out| serde_json::from_slice::<Value>(&out.stdout).ok()?["pid"].as_i64());
    from_hypr.or_else(|| x11_pid(xdotool(&["getactivewindow"]).first()?))
}

/// The processes that own a window on the desktop now (Hyprland; else the visible windows of an X11 desktop).
pub fn window_pids() -> std::collections::HashSet<i64> {
    let hypr = hypr_window_pids();
    if !hypr.is_empty() {
        return hypr;
    }
    xdotool(&["search", "--onlyvisible", "--name", "."])
        .iter()
        .filter_map(|w| x11_pid(w))
        .collect()
}

fn hypr_window_pids() -> std::collections::HashSet<i64> {
    let out = hyprctl()
        .args(["-j", "clients"])
        .output()
        .map(|o| o.stdout)
        .unwrap_or_default();
    let list: Vec<Value> = serde_json::from_slice(&out).unwrap_or_default();
    list.iter().filter_map(|c| c["pid"].as_i64()).collect()
}

pub fn stamp() -> String {
    let out = std::process::Command::new("date")
        .arg("+%m%d-%H%M%S")
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned());
    out.unwrap_or_else(|_| "now".to_owned())
}

/// Whether a look shows a LibreOffice window that comes up by itself over a document (the tip of the day, the welcome).
pub fn in_the_way(text: &str) -> bool {
    text.contains("Show tips on startup") || text.contains("Welcome to LibreOffice")
}

/// The number `[n]` of the first listed element whose line has `needle`.
pub fn id_of(text: &str, needle: &str) -> Option<i64> {
    text.lines()
        .filter(|l| l.starts_with('['))
        .find(|l| l.contains(needle))
        .and_then(|l| l.trim_start_matches('[').split(']').next())
        .and_then(|n| n.parse().ok())
}

/// The window title in the header line of a report.
pub fn title_of(text: &str) -> String {
    text.lines()
        .find(|l| l.starts_with("最前面的程式："))
        .and_then(|l| l.split_once('（'))
        .and_then(|(_, rest)| rest.rsplit_once('）'))
        .map(|(t, _)| t.to_owned())
        .unwrap_or_default()
}

/// Whether the process `pid` was started by this evaluation: every program it opens gets the evaluation's own
/// settings folder in `XDG_CONFIG_HOME` and starts in this crate's folder (Chromium writes over its environment, so
/// the folder is what is left of it), so a window someone else opened meanwhile is never taken for one of ours.
pub fn started_here(pid: i64, config: &Path) -> bool {
    let want = format!("XDG_CONFIG_HOME={}", config.display());
    let env = std::fs::read(format!("/proc/{pid}/environ"))
        .is_ok_and(|env| env.split(|b| *b == 0).any(|v| v == want.as_bytes()));
    let here = std::fs::read_link(format!("/proc/{pid}/cwd"))
        .ok()
        .zip(Path::new(env!("CARGO_MANIFEST_DIR")).canonicalize().ok())
        .is_some_and(|(cwd, crate_dir)| cwd == crate_dir);
    env || here
}

/// Every process number there is now.
pub fn all_pids() -> std::collections::HashSet<i64> {
    let all = std::fs::read_dir("/proc").into_iter().flatten().flatten();
    all.filter_map(|e| e.file_name().to_str()?.parse::<i64>().ok())
        .collect()
}

/// The parent of `pid`.
fn parent_of(pid: i64) -> Option<i64> {
    let status = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    status
        .lines()
        .find_map(|l| l.strip_prefix("PPid:")?.trim().parse().ok())
}

/// The processes started with the evaluation's settings folder in `XDG_CONFIG_HOME`, windows or not: a file manager
/// whose windows are all closed keeps running and takes the next window anyone opens (#698: a later run found it in
/// front and could press nothing). Also what an earlier run left that no longer shows its settings folder (Chromium
/// writes over its environment) but stands in this crate's folder with no parent left to wait for it.
pub fn ours(config: &Path) -> Vec<i64> {
    let want = format!("XDG_CONFIG_HOME={}", config.display());
    let me = i64::from(std::process::id());
    all_pids()
        .into_iter()
        .filter(|pid| *pid != me)
        .filter(|pid| {
            std::fs::read(format!("/proc/{pid}/environ"))
                .is_ok_and(|env| env.split(|b| *b == 0).any(|v| v == want.as_bytes()))
                || (parent_of(*pid) == Some(1) && started_here(*pid, config))
        })
        .collect()
}

/// What a run left open: its windows (Hyprland can list them) and everything else that is new since `procs` and was
/// started here, parents first; never a process that is a child of this run's own test (its helper commands) and never
/// one that was there before (`before` windows, `procs`). A failed step stops the test where it is, so this is what is
/// closed whether the run passed or failed.
pub fn leftovers(
    config: &Path,
    before: &std::collections::HashSet<i64>,
    procs: &std::collections::HashSet<i64>,
) -> Vec<i64> {
    let me = i64::from(std::process::id());
    let mut mine: Vec<i64> = window_pids()
        .difference(before)
        .copied()
        .filter(|pid| started_here(*pid, config))
        .collect();
    let new = all_pids()
        .into_iter()
        .filter(|p| !procs.contains(p) && *p != me);
    let new: Vec<i64> = new
        .filter(|p| parent_of(*p) != Some(me) && started_here(*p, config))
        .collect();
    mine.extend(new);
    // and what it started that has no window left (a file manager stays running in the background)
    let windowless: Vec<i64> = ours(config)
        .into_iter()
        .filter(|p| !mine.contains(p))
        .collect();
    mine.extend(windowless);
    mine.sort_unstable();
    mine.dedup();
    mine
}

/// End `pids` by number, politely and then for good: a program with a "save changes?" question ignores a polite end.
pub fn end(pids: &[i64]) {
    let kill = |args: &[&str]| {
        let _ = std::process::Command::new("kill").args(args).status();
    };
    for pid in pids {
        kill(&[&pid.to_string()]);
    }
    if pids.is_empty() {
        return;
    }
    std::thread::sleep(std::time::Duration::from_millis(1500));
    for pid in pids
        .iter()
        .filter(|p| Path::new(&format!("/proc/{p}")).exists())
    {
        kill(&["-9", &pid.to_string()]);
    }
}

/// Before a run: what an earlier run left is ended, then the processes with windows now are the person's.
pub fn fresh_start(config: &Path) -> std::collections::HashSet<i64> {
    end(&ours(config));
    window_pids()
}
