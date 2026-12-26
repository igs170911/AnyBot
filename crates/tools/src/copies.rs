//! Copies of a project for a Bot's helpers to work in, without knowing who makes them (git worktrees,
//! in `anybot-files`).

use std::path::{Path, PathBuf};

use crate::BoxFuture;

/// Lends copies of projects.
pub trait Copies: Send + Sync + std::fmt::Debug {
    /// A copy of the project `dir` as it is now, what is not committed included; nothing in `dir`
    /// changes. Why not, when there can be none.
    fn lend<'a>(&'a self, dir: &'a Path) -> BoxFuture<'a, Result<Box<dyn LentCopy>, String>>;
}

/// A copy somebody works in.
pub trait LentCopy: Send + Sync {
    /// The project folder in it.
    fn dir(&self) -> &Path;

    /// Put its changes into the project `dir`: all of them, and then the copy is gone, or none of
    /// them (somebody changed the same lines meanwhile), and then it stays. The files that changed.
    fn bring_back<'a>(&'a self, dir: &'a Path) -> BoxFuture<'a, Result<Vec<PathBuf>, String>>;
}

/// Nobody makes copies.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoCopies;

impl Copies for NoCopies {
    fn lend<'a>(&'a self, _dir: &'a Path) -> BoxFuture<'a, Result<Box<dyn LentCopy>, String>> {
        Box::pin(async { Err("no copies of projects here".to_owned()) })
    }
}
