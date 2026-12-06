//! Trying a checked program, putting it in place of the running one, and
//! putting the program before back.

use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::{Error, Result, VERSION_ARG};

/// The folder under `updates/` that keeps a copy of the program before.
pub const BEFORE: &str = "before";

/// Run a checked program once with [`VERSION_ARG`]: it must start here and
/// say `version`. Only ever called after the signature and checksum passed.
pub async fn check_runs(program: &Path, version: &str) -> Result<()> {
    let run = tokio::process::Command::new(program)
        .arg(VERSION_ARG)
        .stdin(std::process::Stdio::null())
        .kill_on_drop(true)
        .output();
    let out = tokio::time::timeout(Duration::from_secs(30), run)
        .await
        .map_err(|_| Error::WontRun("timed out".into()))?
        .map_err(|e| Error::WontRun(e.to_string()))?;
    let said = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    if !out.status.success() || said != version {
        return Err(Error::WontRun(format!("said {said:?}")));
    }
    Ok(())
}

#[cfg(unix)]
pub(crate) fn make_runnable(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
}

#[cfg(not(unix))]
pub(crate) fn make_runnable(_path: &Path) -> std::io::Result<()> {
    Ok(())
}

fn replace(e: impl std::fmt::Display) -> Error {
    Error::Replace(e.to_string())
}

/// Copy `from` next to `to` and rename it over `to`: whoever looks sees the
/// old file or the new one, never half of one.
fn copy_over(from: &Path, to: &Path) -> Result<()> {
    let name = to
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let staged = to.with_file_name(format!(".{name}.new"));
    std::fs::copy(from, &staged).map_err(replace)?;
    let done = make_runnable(&staged).and_then(|()| std::fs::rename(&staged, to));
    if let Err(e) = done {
        let _ = std::fs::remove_file(&staged);
        return Err(replace(e));
    }
    Ok(())
}

fn kept(exe: &Path, updates: &Path) -> PathBuf {
    let name = exe.file_name().unwrap_or_else(|| "anybot".as_ref());
    updates.join(BEFORE).join(name)
}

/// Put `new` in place of the program at `exe`, keeping a copy of the program
/// before under `updates/before/` for [`put_back`].
pub fn replace_exe(exe: &Path, new: &Path, updates: &Path) -> Result<()> {
    let keep = kept(exe, updates);
    if let Some(dir) = keep.parent() {
        std::fs::create_dir_all(dir).map_err(replace)?;
    }
    copy_over(exe, &keep)?;
    copy_over(new, exe)
}

/// Put the program kept by [`replace_exe`] back at `exe`.
pub fn put_back(exe: &Path, updates: &Path) -> Result<()> {
    copy_over(&kept(exe, updates), exe)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn script(dir: &Path, name: &str, body: &str) -> PathBuf {
        let p = dir.join(name);
        std::fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
        make_runnable(&p).unwrap();
        p
    }

    // FR-set-26
    #[tokio::test]
    async fn a_program_is_taken_only_when_it_starts_and_says_the_version() {
        let d = anybot_store::scratch::dir("update-tests", "runs");
        let good = script(&d, "good", "[ \"$1\" = __anybot_version ] && echo 0.2.0");
        assert_eq!(check_runs(&good, "0.2.0").await, Ok(()));
        assert!(matches!(
            check_runs(&good, "0.3.0").await,
            Err(Error::WontRun(_))
        ));
        let broken = script(&d, "broken", "exit 3");
        assert!(check_runs(&broken, "0.2.0").await.is_err());
        let not_a_program = d.join("data");
        std::fs::write(&not_a_program, "not runnable").unwrap();
        assert!(check_runs(&not_a_program, "0.2.0").await.is_err());
    }

    // FR-set-26
    #[test]
    fn the_new_program_takes_the_place_and_the_old_one_can_come_back() {
        let d = anybot_store::scratch::dir("update-tests", "swap");
        let exe = d.join("bin/anybot");
        std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
        std::fs::write(&exe, "old").unwrap();
        let new = d.join("anybot-linux-x86_64");
        std::fs::write(&new, "new").unwrap();
        let updates = d.join("updates");
        replace_exe(&exe, &new, &updates).unwrap();
        assert_eq!(std::fs::read_to_string(&exe).unwrap(), "new");
        assert_eq!(
            std::fs::read_to_string(updates.join("before/anybot")).unwrap(),
            "old"
        );
        put_back(&exe, &updates).unwrap();
        assert_eq!(std::fs::read_to_string(&exe).unwrap(), "old");
        // nothing half-written stays next to the program
        let names: Vec<String> = std::fs::read_dir(exe.parent().unwrap())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, vec!["anybot".to_owned()]);
    }

    #[test]
    fn a_folder_that_cannot_be_written_says_so() {
        let d = anybot_store::scratch::dir("update-tests", "nowrite");
        let missing = d.join("nope/anybot");
        let r = replace_exe(&missing, &d.join("also-missing"), &d.join("updates"));
        assert!(matches!(r, Err(Error::Replace(_))));
    }
}
