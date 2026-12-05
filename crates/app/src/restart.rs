//! 「重新啟動」 (FR-set-18, 28): the program replaces itself with a fresh copy
//! of itself, same arguments, same process id (so whatever watches the PID,
//! e2e or a service manager, still sees AnyBot).

/// Run this program again in place of the current one. Returns only when that fails.
#[cfg(unix)]
pub fn start_again() -> Result<(), String> {
    use std::os::unix::process::CommandExt;
    let me = std::env::current_exe().map_err(|e| format!("cannot find this program: {e}"))?;
    println!("restarting");
    let err = std::process::Command::new(me)
        .args(std::env::args_os().skip(1))
        .exec();
    Err(format!("cannot start again: {err}"))
}

/// Run this program again: elsewhere a new process takes over, then this one ends.
#[cfg(not(unix))]
pub fn start_again() -> Result<(), String> {
    let me = std::env::current_exe().map_err(|e| format!("cannot find this program: {e}"))?;
    std::process::Command::new(me)
        .args(std::env::args_os().skip(1))
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("cannot start again: {e}"))
}
