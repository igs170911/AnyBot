//! Running git (and GitHub's `gh`) for the person: their settings and sign-in, never a question.

use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use tokio::process::Command;

use super::RepoError;

/// One command may take this long; its hooks may run the project's tests.
const WAIT: Duration = Duration::from_secs(600);
/// How much of what went wrong is passed on, in characters: the end says why.
const SAID: usize = 600;

/// Of the surroundings AnyBot was started in, what would send git to another repository.
const FOREIGN: [&str; 6] = [
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_COMMON_DIR",
    "GIT_NAMESPACE",
    "GIT_PREFIX",
];

/// Run git in `dir`; `paths` are names as they are, not patterns.
pub(super) async fn git(dir: &Path, args: &[&str], paths: &[&str]) -> Result<String, RepoError> {
    let mut c = Command::new("git");
    c.args(args).env("GIT_LITERAL_PATHSPECS", "1");
    if !paths.is_empty() {
        c.arg("--").args(paths);
    }
    told(run(c, dir).await)
}

/// Run git in `dir` with another index than the repository's own, so what is staged there stays as it is.
pub(super) async fn git_aside(
    dir: &Path,
    args: &[&str],
    index: &Path,
) -> Result<String, RepoError> {
    let mut c = Command::new("git");
    c.args(args);
    told(run_with(c, dir, Some(index)).await)
}

fn told(got: Result<String, Trouble>) -> Result<String, RepoError> {
    match got {
        Err(Trouble::Missing) => Err(RepoError::NoGit),
        Err(Trouble::Said(s)) => Err(RepoError::Failed(s)),
        Ok(out) => Ok(out),
    }
}

/// What kept a program from doing its work.
#[derive(Debug)]
pub(super) enum Trouble {
    /// It is not on this computer.
    Missing,
    /// It said this, or the system did.
    Said(String),
}

pub(super) async fn run(c: Command, dir: &Path) -> Result<String, Trouble> {
    run_with(c, dir, None).await
}

async fn run_with(mut c: Command, dir: &Path, index: Option<&Path>) -> Result<String, Trouble> {
    if !dir.is_dir() {
        return Err(Trouble::Said(dir.display().to_string()));
    }
    for name in FOREIGN {
        c.env_remove(name);
    }
    if let Some(index) = index {
        c.env("GIT_INDEX_FILE", index);
    }
    let out = c
        .current_dir(dir)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GCM_INTERACTIVE", "never")
        .env("GH_PROMPT_DISABLED", "1")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_EDITOR", "true")
        .env("LC_ALL", "C.UTF-8")
        .stdin(Stdio::null())
        .kill_on_drop(true)
        .output();
    let out = tokio::time::timeout(WAIT, out)
        .await
        .map_err(|_| Trouble::Said("timed out".into()))?
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => Trouble::Missing,
            _ => Trouble::Said(e.to_string()),
        })?;
    if out.status.success() {
        return Ok(String::from_utf8_lossy(&out.stdout).into_owned());
    }
    let mut said = String::from_utf8_lossy(&out.stderr).trim().to_owned();
    if said.is_empty() {
        String::from_utf8_lossy(&out.stdout)
            .trim()
            .clone_into(&mut said);
    }
    let over = said.chars().count().saturating_sub(SAID);
    Err(Trouble::Said(said.chars().skip(over).collect()))
}

pub(super) fn lines(out: &str) -> Vec<String> {
    out.lines().map(str::to_owned).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn said(program: &str, args: &[&str]) -> Result<String, Trouble> {
        let mut c = Command::new(program);
        c.args(args);
        run(c, Path::new(".")).await
    }

    #[tokio::test]
    async fn a_program_that_is_not_there_is_told_from_one_that_failed() {
        let none = said("no-such-program-here", &[]).await;
        assert!(matches!(none, Err(Trouble::Missing)));
        let failed = said("git", &["no-such-command"]).await;
        assert!(matches!(failed, Err(Trouble::Said(why)) if why.contains("no-such-command")));
        let gone = git(Path::new("/no/such/folder"), &["status"], &[]).await;
        assert!(
            matches!(gone, Err(RepoError::Failed(_))),
            "not: there is no git"
        );
    }

    #[tokio::test]
    async fn of_a_long_complaint_the_end_is_kept() {
        let long = format!("alias.x=!echo {} the end >&2; false", "字".repeat(2 * SAID));
        let Err(Trouble::Said(why)) = said("git", &["-c", &long, "x"]).await else {
            panic!("it fails");
        };
        assert!(
            why.ends_with("the end") && why.chars().count() == SAID,
            "{why}"
        );
    }
}
