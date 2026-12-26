//! The project's own git, for what the person asks for in 「寫程式」: a copy of their own for a
//! conversation (a git worktree), a commit, and a pull request. Nothing here runs unless a button
//! was pressed, except reading. It uses the person's git with their settings and hooks.

mod clone;
mod copy;
mod lend;
#[cfg(test)]
mod lend_tests;
#[cfg(test)]
mod prop_tests;
mod pull;
mod run;
#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};

use serde::Serialize;

pub use clone::{Source, clone};
pub use copy::{Copied, drop_copy, own_copy};
pub use lend::{Lent, bring_back, lend};
pub use pull::{Checks, Pull};
use run::{git, lines};

/// Commits named in what a pull request would hold, at most.
const MAX_COMMITS: &str = "50";

/// Why something with the project's git did not work.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RepoError {
    /// There is no git on this computer.
    NoGit,
    /// The folder is in no repository.
    None,
    /// The repository has no commit yet.
    Empty,
    /// `origin` is not on GitHub, or there is none.
    NoGitHub,
    /// Nothing that was named has changed.
    Nothing,
    /// Something else, as git said it.
    Failed(String),
}

impl RepoError {
    fn io(e: impl std::fmt::Display) -> Self {
        Self::Failed(e.to_string())
    }

    /// The code the web page has words for.
    pub fn code(&self) -> &'static str {
        match self {
            Self::NoGit => "repo_no_git",
            Self::None => "repo_none",
            Self::Empty => "repo_empty",
            Self::NoGitHub => "repo_no_github",
            Self::Nothing => "repo_nothing",
            Self::Failed(_) => "repo_failed",
        }
    }

    /// What the words of [`Self::code`] are filled in with.
    pub fn why(&self) -> &str {
        match self {
            Self::Failed(s) => s,
            _ => "",
        }
    }
}

/// Where the repository stands.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct RepoState {
    /// The branch the folder is on; `None` when it is on none.
    pub branch: Option<String>,
    /// The branch pull requests go into, when `origin` names one.
    pub base: Option<String>,
    /// Files that are not committed, from the project folder (`../` when beside it).
    pub files: Vec<String>,
    /// First lines of the commits `base` does not have, the newest first.
    pub commits: Vec<String>,
    /// How many of them were never pushed.
    pub unpushed: usize,
    /// `owner/name` on GitHub.
    pub github: Option<String>,
    /// Whether this is a conversation's own copy.
    pub own: bool,
}

/// The repository a project folder is in.
#[derive(Debug, Clone)]
pub struct Repo {
    root: PathBuf,
    /// The project inside `root`, with a `/` at the end; empty when it is the root.
    prefix: String,
    own: bool,
}

impl Repo {
    /// The repository around `dir`.
    pub async fn of(dir: &Path) -> Result<Self, RepoError> {
        let out = git(dir, &["rev-parse", "--show-toplevel", "--show-prefix"], &[]).await;
        let out = match out {
            Err(RepoError::Failed(_)) => return Err(RepoError::None),
            other => other?,
        };
        let mut said = out.lines();
        let root = said.next().filter(|r| !r.is_empty());
        Ok(Self {
            root: PathBuf::from(root.ok_or(RepoError::None)?),
            prefix: said.next().unwrap_or_default().to_owned(),
            own: anybot_tools::paths::copied_from(dir).is_some(),
        })
    }

    async fn git(&self, args: &[&str], paths: &[&str]) -> Result<String, RepoError> {
        git(&self.root, args, paths).await
    }

    /// The first line git says, when it says one.
    async fn one(&self, args: &[&str]) -> Option<String> {
        let out = self.git(args, &[]).await.ok()?;
        let line = out.lines().next()?.trim().to_owned();
        (!line.is_empty()).then_some(line)
    }

    /// Files with changes that are not committed, from the root.
    async fn dirty(&self) -> Result<Vec<(String, bool)>, RepoError> {
        let args = ["status", "--porcelain=v1", "-z", "--no-renames", "-uall"];
        let out = self.git(&args, &[]).await?;
        Ok(out
            .split('\0')
            .filter(|e| e.len() > 3)
            .map(|e| (e[3..].to_owned(), e.starts_with("??")))
            .collect())
    }

    /// A path from the root, as it is called from the project.
    fn shown(&self, path: &str) -> String {
        match path.strip_prefix(self.prefix.as_str()) {
            Some(inner) => inner.to_owned(),
            None => format!("{}{path}", "../".repeat(self.prefix.matches('/').count())),
        }
    }

    /// The branch pull requests go into.
    async fn base(&self) -> Option<String> {
        let head = ["symbolic-ref", "--short", "refs/remotes/origin/HEAD"];
        if let Some(name) = self.one(&head).await {
            return name.strip_prefix("origin/").map(str::to_owned);
        }
        for name in ["main", "master"] {
            if self.on_origin(name).await {
                return Some(name.to_owned());
            }
        }
        None
    }

    /// Whether `origin` had this branch when it was last heard of.
    async fn on_origin(&self, branch: &str) -> bool {
        let name = format!("refs/remotes/origin/{branch}");
        let args = ["rev-parse", "--verify", "--quiet", &name];
        self.one(&args).await.is_some()
    }

    async fn branch(&self) -> Option<String> {
        self.one(&["symbolic-ref", "--short", "--quiet", "HEAD"])
            .await
    }

    /// Where it stands now. Reads only.
    pub async fn state(&self) -> Result<RepoState, RepoError> {
        let files = self.dirty().await?;
        let base = self.base().await;
        let mut commits = Vec::new();
        if let Some(base) = &base {
            let range = format!("refs/remotes/origin/{base}..HEAD");
            let args = ["log", "--format=%s", "-n", MAX_COMMITS, &range];
            commits = lines(&self.git(&args, &[]).await.unwrap_or_default());
        }
        let count = ["rev-list", "--count", "HEAD", "--not", "--remotes=origin"];
        let unpushed = self.one(&count).await.and_then(|n| n.parse().ok());
        Ok(RepoState {
            branch: self.branch().await,
            files: files.iter().map(|(p, _)| self.shown(p)).collect(),
            commits,
            unpushed: unpushed.unwrap_or(0),
            github: self.github().await,
            own: self.own,
            base,
        })
    }

    /// Commit these files (as [`RepoState::files`] calls them) and no others: what the person had
    /// staged stays staged (INV-work-5). Returns the commit.
    pub async fn commit(&self, message: &str, files: &[String]) -> Result<String, RepoError> {
        let dirty = self.dirty().await?;
        let named: Vec<&(String, bool)> = dirty
            .iter()
            .filter(|(p, _)| files.contains(&self.shown(p)))
            .collect();
        if named.is_empty() {
            return Err(RepoError::Nothing);
        }
        let all: Vec<&str> = named.iter().map(|(p, _)| p.as_str()).collect();
        let new: Vec<&str> = named
            .iter()
            .filter_map(|(p, new)| new.then_some(p.as_str()))
            .collect();
        // git commits by name only what it has heard of
        if !new.is_empty() {
            self.git(&["add", "--intent-to-add"], &new).await?;
        }
        let args = ["commit", "--quiet", "--only", "-m", message];
        if let Err(e) = self.git(&args, &all).await {
            if !new.is_empty() {
                let _ = self.git(&["reset", "--quiet"], &new).await;
            }
            return Err(e);
        }
        self.one(&["rev-parse", "HEAD"])
            .await
            .ok_or(RepoError::Empty)
    }
}
