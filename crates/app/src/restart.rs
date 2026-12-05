//! 「重新啟動」 (FR-set-18, 28): the program replaces itself with a fresh copy
//! of itself, same arguments, same process id (so whatever watches the PID,
//! e2e or a service manager, still sees AnyBot). The path is the one taken
//! when the program started: after an update replaced the file, the system
//! would name the old, deleted one.

/// Run the program at `me` (this one, or the update that replaced its file)
/// in place of the current one. Returns only when that fails.
#[cfg(unix)]
pub fn start_again(me: &std::path::Path) -> Result<(), String> {
    use std::os::unix::process::CommandExt;
    println!("restarting");
    let err = std::process::Command::new(me)
        .args(std::env::args_os().skip(1))
        .exec();
    Err(format!("cannot start again: {err}"))
}

/// Run the program at `me` again: elsewhere a new process takes over, then this one ends.
#[cfg(not(unix))]
pub fn start_again(me: &std::path::Path) -> Result<(), String> {
    std::process::Command::new(me)
        .args(std::env::args_os().skip(1))
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("cannot start again: {e}"))
}
