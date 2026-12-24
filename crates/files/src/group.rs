//! The group of a command: the command and everything it started, ended as one.
//! Unix has process groups for it. Windows does not: there the tree below the
//! command is ended, which misses what outlives its own starter.

/// End group `pgid` at once.
#[cfg(unix)]
pub(crate) fn end(pgid: i32) {
    use nix::sys::signal::{Signal, killpg};
    if pgid > 0 {
        let _ = killpg(nix::unistd::Pid::from_raw(pgid), Signal::SIGKILL);
    }
}

/// End the program `pgid` and all below it.
#[cfg(not(unix))]
pub(crate) fn end(pgid: i32) {
    if pgid > 0 {
        let _ = std::process::Command::new("taskkill")
            .args(["/T", "/F", "/PID", &pgid.to_string()])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
    }
}

/// Whether any process of group `pgid` is still there.
#[cfg(unix)]
pub(crate) fn alive(pgid: i32) -> bool {
    pgid > 0 && nix::sys::signal::killpg(nix::unistd::Pid::from_raw(pgid), None).is_ok()
}

/// A group cannot be looked up here: nothing is noted for the next start.
#[cfg(not(unix))]
pub(crate) fn alive(_pgid: i32) -> bool {
    false
}

/// The group this program is in.
#[cfg(unix)]
pub(crate) fn mine() -> u32 {
    nix::unistd::getpgrp().as_raw().unsigned_abs()
}

/// There are no groups: this program itself.
#[cfg(not(unix))]
pub(crate) fn mine() -> u32 {
    std::process::id()
}

/// Whether the program that started this one is still `parent`.
#[cfg(unix)]
pub(crate) fn started_by(parent: i32) -> bool {
    nix::unistd::getppid().as_raw() == parent
}

/// Not known here; the watchdog leaves before it asks ([`alive`]).
#[cfg(not(unix))]
pub(crate) fn started_by(_parent: i32) -> bool {
    true
}
