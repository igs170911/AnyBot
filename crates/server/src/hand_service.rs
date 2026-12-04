//! What keeps a hand running after a reboot (FR-mach-23): `anybot join` only
//! writes the files into the hand's own data folder and says which commands
//! switch them on; it never runs `systemctl` or `launchctl` itself.
//!
//! * Linux: a systemd user unit ([`systemd`]).
//! * macOS: a small `AnyBot Hand.app` that the permissions of the system
//!   attach to ([`app`]) and a launchd agent that starts it ([`launchd`]).

#[cfg(any(target_os = "macos", test))]
mod app;
#[cfg(any(target_os = "macos", test))]
mod launchd;
#[cfg(any(target_os = "linux", test))]
mod systemd;

use std::path::Path;

/// Write what keeps the hand of `dir` running, and return what to tell the
/// user to run; `None` where this system has nothing to write.
#[cfg(target_os = "linux")]
pub(crate) fn write(dir: &Path, exe: &Path, host_name: &str) -> std::io::Result<Option<String>> {
    systemd::write_unit(dir, exe, host_name).map(Some)
}

/// Write what keeps the hand of `dir` running, and return what to tell the
/// user to run; `None` where this system has nothing to write.
#[cfg(target_os = "macos")]
pub(crate) fn write(dir: &Path, exe: &Path, _: &str) -> std::io::Result<Option<String>> {
    let bundle = app::make(dir, exe)?;
    launchd::write_agent(dir, &bundle).map(Some)
}

/// Write what keeps the hand of `dir` running, and return what to tell the
/// user to run; `None` where this system has nothing to write.
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub(crate) fn write(_: &Path, _: &Path, _: &str) -> std::io::Result<Option<String>> {
    Ok(None)
}
