//! 「重新啟動」 (FR-set-18, 28): the program replaces itself with a fresh copy
//! of itself, same arguments, same process id (so whatever watches the PID,
//! e2e or a service manager, still sees AnyBot). The path is the one taken
//! when the program started: after an update replaced the file, the system
//! would name the old, deleted one.

/// Run the program at `me` (this one, or the update that replaced its file)
/// in place of the current one. Returns only when that fails.
pub fn start_again(me: &std::path::Path) -> Result<(), String> {
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    start_with(me, &args)
}

/// Run the program at `me` with `args` in place of the current one.
#[cfg(unix)]
pub fn start_with(me: &std::path::Path, args: &[std::ffi::OsString]) -> Result<(), String> {
    use std::os::unix::process::CommandExt;
    println!("restarting");
    let err = std::process::Command::new(me).args(args).exec();
    Err(format!("cannot start again: {err}"))
}

/// Run the program at `me` with `args`: elsewhere a new process takes over, then this one ends.
#[cfg(not(unix))]
pub fn start_with(me: &std::path::Path, args: &[std::ffi::OsString]) -> Result<(), String> {
    std::process::Command::new(me)
        .args(args)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("cannot start again: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    // FR-set-18: a program that cannot start again says so and the caller goes on (it is not replaced)
    #[cfg(unix)]
    #[test]
    fn a_missing_program_is_an_error_not_a_crash() {
        let err = start_with(std::path::Path::new("/nonexistent/anybot"), &[]).unwrap_err();
        assert!(err.starts_with("cannot start again"), "{err}");
    }
}
