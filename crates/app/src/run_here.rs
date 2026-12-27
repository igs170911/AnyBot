//! `anybot __anybot_run [args]`: start this program again with the programs the person's own terminal finds.
//! A background service or an app opened from its icon has a bare PATH, so Claude Code, Codex and OpenCode in
//! the person's folders looked "not installed". Same script as the Linux packages' `anybot-run`.

use std::ffi::OsString;
use std::os::unix::process::CommandExt;
use std::process::Command;

/// The first argument that asks for it.
pub const ARG: &str = "__anybot_run";

const SCRIPT: &str = include_str!("../../../scripts/native/anybot-run");

/// Become the script, which becomes this program with `args`; comes back only with why it could not.
pub fn start(args: &[OsString]) -> String {
    let me = match std::env::current_exe() {
        Ok(me) => me,
        Err(e) => return format!("cannot find this program: {e}"),
    };
    let e = Command::new("/bin/sh")
        .args(["-c", SCRIPT])
        .arg(me)
        .args(args)
        .exec();
    format!("cannot start /bin/sh: {e}")
}
