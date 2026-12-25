//! A conversation's own copy of a project: a git worktree on a branch of its own.

use std::path::{Path, PathBuf};

use super::run::git;
use super::{Repo, RepoError};

/// Names tried before giving up.
const TRIES: usize = 1_000;

/// A copy that was made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Copied {
    /// The project folder in it.
    pub dir: PathBuf,
    /// The branch it is on.
    pub branch: String,
}

/// Make a copy of the project `dir` below `base`, on a new branch that starts at the project's last
/// commit. The folder it comes from, its branch and what is not committed there stay as they are
/// (INV-work-6).
pub async fn own_copy(dir: &Path, base: &Path) -> Result<Copied, RepoError> {
    let repo = Repo::of(dir).await?;
    if repo.one(&["rev-parse", "--verify", "HEAD"]).await.is_none() {
        return Err(RepoError::Empty);
    }
    // a copy of a copy is named after the folder it all began with
    let first = anybot_tools::paths::copied_from(&repo.root).unwrap_or_else(|| repo.root.clone());
    let name = first.file_name().unwrap_or_default().to_string_lossy();
    std::fs::create_dir_all(base).map_err(RepoError::io)?;
    let mut last = RepoError::None;
    for n in 1..TRIES {
        let root = base.join(format!("{name}-{n}"));
        let branch = format!("anybot/{name}-{n}");
        let branch = branch.replace(|c: char| !(c.is_alphanumeric() || "/-_.".contains(c)), "-");
        let taken = ["rev-parse", "--verify", "--quiet"];
        let local = format!("refs/heads/{branch}");
        let used = repo.one(&[&taken[..], &[&local]].concat()).await.is_some();
        if used || root.exists() || repo.on_origin(&branch).await {
            continue;
        }
        let at = root.to_string_lossy();
        let args = ["worktree", "add", "--quiet", "-b", &branch, &at, "HEAD"];
        match repo.git(&args, &[]).await {
            Ok(_) => {
                let dir = root.join(&repo.prefix);
                // the project's folder may hold nothing that is committed
                std::fs::create_dir_all(&dir).map_err(RepoError::io)?;
                let dir = std::fs::canonicalize(&dir).map_err(RepoError::io)?;
                return Ok(Copied { dir, branch });
            }
            // another conversation may have taken the name just now
            Err(e) if root.exists() || n < 3 => last = e,
            Err(e) => return Err(e),
        }
    }
    Err(last)
}

/// Remove a copy nobody works in any more. Git keeps it when something in it is not committed; its
/// branch, and so every commit, always stays. Returns whether it is gone.
pub async fn drop_copy(dir: &Path) -> bool {
    let Some(first) = anybot_tools::paths::copied_from(dir) else {
        return false;
    };
    let Ok(repo) = Repo::of(dir).await else {
        return false;
    };
    let at = repo.root.to_string_lossy();
    let main = first.ancestors().find(|d| d.join(".git").is_dir());
    let main = main.unwrap_or(&first);
    git(main, &["worktree", "remove", &at], &[]).await.is_ok()
}
