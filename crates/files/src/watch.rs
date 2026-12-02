//! Commands end with AnyBot (NFR-files-5). Every command runs in its own
//! process group; AnyBot ends the group when the user stops it. For when
//! AnyBot itself dies (a crash, `kill -9`):
//!
//! * A watchdog: AnyBot starts itself as `anybot __anybot_watch <pgid> <pid>`
//!   next to each command, in a group of its own. It checks a few times a
//!   second; when AnyBot (`<pid>`) is no longer its parent it ends the whole
//!   group and leaves, and it leaves by itself once the group is gone. Linux
//!   and macOS alike.
//! * At start, the groups the last run noted in the database and did not see
//!   end are ended ([`end_leftovers`]), for a watchdog that died too.
//!
//! Not `PR_SET_PDEATHSIG`: setting it on the command needs code between fork
//! and exec (`pre_exec`, unsafe, which this code base forbids); it fires when
//! the forking *thread* ends, not the process (tokio's threads come and go);
//! and it only reaches the first process, not what that one started.

use std::ffi::OsString;
use std::path::Path;
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;

use anybot_store::Db;
use anybot_tools::ToolContext;
use nix::sys::signal::{Signal, killpg};
use nix::unistd::{Pid, getppid};

use super::jobs::Job;

/// The first argument that makes the binary a watchdog instead of the app.
pub const WATCH_ARG: &str = "__anybot_watch";

/// How often the watchdog looks.
const EVERY: Duration = Duration::from_millis(200);

/// What tells the first process of a group from a later process that got the
/// same number: its start time.
pub fn start_mark(pid: i32) -> Option<String> {
    if cfg!(target_os = "linux") {
        let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        // after the name in parentheses: field 3 is the first, start time is field 22
        let rest = stat.rsplit_once(')')?.1;
        return rest.split_whitespace().nth(19).map(str::to_owned);
    }
    let out = std::process::Command::new("ps")
        .args(["-o", "lstart=", "-p", &pid.to_string()])
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    (!text.is_empty()).then_some(text)
}

/// Whether any process of group `pgid` is still there.
fn group_alive(pgid: i32) -> bool {
    pgid > 0 && killpg(Pid::from_raw(pgid), None).is_ok()
}

/// Whether group `pgid` is the one noted with `mark`: a group number cannot be
/// given to a new process while the group lives, so only a first process that
/// is there with another start time says it is someone else's.
fn is_ours(pgid: i32, mark: &str) -> bool {
    start_mark(pgid).is_none_or(|m| m == mark)
}

/// The watchdog process: `args` are `<pgid> <parent pid>`. Never returns.
pub fn watch(args: &[OsString]) -> ! {
    let num = |i: usize| -> i32 {
        args.get(i)
            .and_then(|a| a.to_str())
            .and_then(|s| s.parse().ok())
            .unwrap_or(0)
    };
    let (pgid, parent) = (num(0), num(1));
    if pgid <= 0 || parent <= 0 {
        std::process::exit(2);
    }
    loop {
        if !group_alive(pgid) {
            std::process::exit(0);
        }
        if getppid().as_raw() != parent {
            let _ = killpg(Pid::from_raw(pgid), Signal::SIGKILL);
            std::process::exit(0);
        }
        std::thread::sleep(EVERY);
    }
}

/// Start a watchdog (`program` is the AnyBot binary) for group `pgid`.
fn start_watchdog(program: &Path, pgid: i32) {
    let child = tokio::process::Command::new(program)
        .arg(WATCH_ARG)
        .arg(pgid.to_string())
        .arg(std::process::id().to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn();
    if let Ok(mut child) = child {
        // reap it when it leaves
        tokio::spawn(async move {
            let _ = child.wait().await;
        });
    }
}

/// Note the command's group and give it a watchdog (`watchdog` is the AnyBot
/// binary), so it ends with AnyBot; forget it when it is gone.
pub(crate) async fn track(watchdog: Option<&Path>, ctx: &ToolContext, job: &Arc<Job>) {
    let pgid = job.pgid();
    if pgid <= 0 {
        return;
    }
    note(&ctx.db, pgid, ctx.bot_id).await;
    if let Some(program) = watchdog {
        start_watchdog(program, pgid);
    }
    let (db, mut exit) = (ctx.db.clone(), job.exit.clone());
    tokio::spawn(async move {
        let _ = exit.wait_for(Option::is_some).await;
        ended(&db, pgid).await;
    });
}

/// Note group `pgid` of `bot_id` until it is gone.
async fn note(db: &Db, pgid: i32, bot_id: i64) {
    if let Some(mark) = start_mark(pgid) {
        // a missed note only costs the clean-up at the next start
        let _ = db.command_started(i64::from(pgid), mark, bot_id).await;
    }
}

/// The first process of `pgid` ended: forget the group, unless something it
/// started is still in it (then the next start ends it).
async fn ended(db: &Db, pgid: i32) {
    if !group_alive(pgid) {
        let _ = db.command_ended(i64::from(pgid)).await;
    }
}

/// End the command groups the last run left behind; how many there were.
pub async fn end_leftovers(db: &Db) -> usize {
    let Ok(left) = db.take_command_groups().await else {
        return 0;
    };
    let mut ended = 0;
    for (pgid, mark) in left {
        let Ok(pgid) = i32::try_from(pgid) else {
            continue;
        };
        if group_alive(pgid) && is_ours(pgid, &mark) {
            let _ = killpg(Pid::from_raw(pgid), Signal::SIGKILL);
            ended += 1;
        }
    }
    ended
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_process_has_a_start_mark_and_a_gone_one_has_none() {
        let me = i32::try_from(std::process::id()).unwrap();
        let mark = start_mark(me).unwrap();
        assert!(!mark.is_empty());
        assert_eq!(start_mark(me), Some(mark.clone()));
        assert!(is_ours(me, &mark));
        assert!(!is_ours(me, "something else"));
        assert_eq!(start_mark(i32::MAX - 1), None);
        assert!(!group_alive(i32::MAX - 1));
    }
}
