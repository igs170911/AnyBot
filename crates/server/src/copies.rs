//! Copies of a project for a Bot's helpers: git worktrees beside the ones conversations have.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use anybot_files::repo::{self, Lent, RepoError};
use anybot_tools::{BoxFuture, Copies, LentCopy};
use tokio::sync::Mutex;

/// A folder of AnyBot's in the person's home, beside the Bots' work folders.
pub(crate) fn place(what: &str) -> Option<PathBuf> {
    Some(std::env::home_dir()?.join("AnyBot").join(what))
}

/// Makes the copies; one at a time is made or brought back, so two helpers that end together do not
/// both write into the project.
#[derive(Debug, Clone, Default)]
pub(crate) struct ProjectCopies {
    one: Arc<Mutex<()>>,
}

struct Copy {
    lent: Lent,
    one: Arc<Mutex<()>>,
}

fn why(e: &RepoError) -> String {
    match e {
        RepoError::Failed(said) => said.clone(),
        other => other.code().to_owned(),
    }
}

impl Copies for ProjectCopies {
    fn lend<'a>(&'a self, dir: &'a Path) -> BoxFuture<'a, Result<Box<dyn LentCopy>, String>> {
        Box::pin(async move {
            let base = place("worktrees").ok_or("no home folder")?;
            let _one = self.one.lock().await;
            let lent = repo::lend(dir, &base).await.map_err(|e| why(&e))?;
            let one = self.one.clone();
            Ok(Box::new(Copy { lent, one }) as Box<dyn LentCopy>)
        })
    }
}

impl LentCopy for Copy {
    fn dir(&self) -> &Path {
        &self.lent.dir
    }

    fn bring_back<'a>(&'a self, dir: &'a Path) -> BoxFuture<'a, Result<Vec<PathBuf>, String>> {
        Box::pin(async move {
            let _one = self.one.lock().await;
            repo::bring_back(&self.lent, dir).await.map_err(|e| why(&e))
        })
    }
}
