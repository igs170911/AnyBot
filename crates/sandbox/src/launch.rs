//! The launcher: `anybot __anybot_sandbox <spec> -- program args`. It closes
//! this process in and then becomes the program, so a terminal (a pty only
//! copies the program and its arguments) is closed in too.

use std::ffi::OsString;

use super::spec::Spec;
use super::words;

/// The first argument that makes the binary the launcher instead of the app.
pub const LAUNCH_ARG: &str = "__anybot_sandbox";

/// Close this process in and become the program. It never returns; anything
/// wrong and the program does not run (never without the sandbox it was asked for).
pub fn launch(args: &[OsString]) -> ! {
    let fail = |code: i32, text: String| -> ! {
        eprintln!("{text}");
        std::process::exit(code)
    };
    let (spec, program) =
        Spec::from_args(args).unwrap_or_else(|e| fail(126, words::not_applied(&e)));
    if let Err(e) = apply(&spec) {
        fail(126, words::not_applied(&e));
    }
    let name = program.first().cloned().unwrap_or_default();
    let e = become_program(&program);
    fail(
        127,
        words::cannot_run(&name.to_string_lossy(), &e.to_string()),
    )
}

#[cfg(unix)]
fn become_program(program: &[OsString]) -> std::io::Error {
    use std::os::unix::process::CommandExt;
    let Some((name, rest)) = program.split_first() else {
        return std::io::Error::other(words::NO_PROGRAM);
    };
    std::process::Command::new(name).args(rest).exec()
}

#[cfg(not(unix))]
fn become_program(_: &[OsString]) -> std::io::Error {
    std::io::Error::other(words::NO_LANDLOCK)
}

#[cfg(target_os = "linux")]
fn apply(spec: &Spec) -> Result<(), String> {
    use super::{expand, landlock_sys, no_network, plan};
    use std::path::PathBuf;
    let search: Vec<PathBuf> = vec![spec.work.clone(), spec.home.clone()];
    let no_read = expand::paths(&spec.deny_read, &search);
    let no_write = expand::paths(&spec.deny_write, &search);
    if !spec.boxed {
        return landlock_sys::restrict(&plan::plan(&no_read, &no_write, &spec.work), false);
    }
    let places = no_network::BUILD_PLACES;
    let places: Vec<PathBuf> = places
        .iter()
        .map(|p| spec.home.join(p))
        .chain(no_network::SYSTEM_PLACES.iter().map(PathBuf::from))
        .collect();
    landlock_sys::restrict(&plan::boxed(&no_read, &no_write, &spec.work, &places), true)?;
    no_network::close()
}

#[cfg(not(target_os = "linux"))]
fn apply(_: &Spec) -> Result<(), String> {
    Err(words::NO_LANDLOCK.to_owned())
}
