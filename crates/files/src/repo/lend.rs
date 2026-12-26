//! A copy of a project lent to a helper of a conversation, and its changes brought back.
//!
//! Unlike a conversation's own copy ([`super::own_copy`]) it starts from the project as it is now,
//! what is not committed included, and its changes come back as changes nobody has committed.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use super::run::{git, git_aside};
use super::{Repo, RepoError, own_copy};

/// A lent copy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lent {
    /// The project folder in it.
    pub dir: PathBuf,
    /// The branch it is on.
    pub branch: String,
    /// The project as it was then: a git tree.
    tree: String,
}

/// Copy the project `dir`, as it is now, below `base`. Nothing in `dir` changes (INV-help-2).
pub async fn lend(dir: &Path, base: &Path) -> Result<Lent, RepoError> {
    let tree = tree_now(&Repo::of(dir).await?).await?;
    let made = own_copy(dir, base).await?;
    let copy = Repo::of(&made.dir).await?;
    copy.git(&["read-tree", "-u", "--reset", &tree], &[])
        .await?;
    // (an empty folder of the project may be gone with its last file)
    std::fs::create_dir_all(&made.dir).map_err(RepoError::io)?;
    Ok(Lent {
        dir: made.dir,
        branch: made.branch,
        tree,
    })
}

/// Put what was changed in `lent` into the project `dir`: all of it, or (when the same lines were
/// changed there meanwhile) none of it, and then the copy stays. The files that changed, in `dir`'s
/// repository.
pub async fn bring_back(lent: &Lent, dir: &Path) -> Result<Vec<PathBuf>, RepoError> {
    let copy = Repo::of(&lent.dir).await?;
    let project = Repo::of(dir).await?;
    let now = tree_now(&copy).await?;
    let names = [
        "diff",
        "--name-only",
        "--no-renames",
        "-z",
        &lent.tree,
        &now,
    ];
    let names = copy.git(&names, &[]).await?;
    let files: Vec<PathBuf> = names
        .split('\0')
        .filter(|n| !n.is_empty())
        .map(|n| project.root.join(n))
        .collect();
    if !files.is_empty() {
        let patch = aside(&copy, "patch").await?;
        let to = format!("--output={}", patch.display());
        let args = [
            "diff",
            "--binary",
            "--full-index",
            "--no-renames",
            "--no-ext-diff",
            "--no-textconv",
            "--no-color",
            "--src-prefix=a/",
            "--dst-prefix=b/",
            &to,
            &lent.tree,
            &now,
        ];
        let at = patch.to_string_lossy();
        let put = async {
            copy.git(&args, &[]).await?;
            // from the top, so no path in it is left out
            git(&project.root, &["apply", "--whitespace=nowarn", &at], &[]).await
        }
        .await;
        let _ = std::fs::remove_file(&patch);
        put?;
    }
    give_up(&copy, &project, &lent.branch).await;
    Ok(files)
}

/// Take the copy away; its branch too, unless the helper committed something on it.
async fn give_up(copy: &Repo, project: &Repo, branch: &str) {
    let at = copy.root.to_string_lossy();
    let gone = ["worktree", "remove", "--force", &at];
    if project.git(&gone, &[]).await.is_ok() {
        let _ = project.git(&["branch", "--delete", branch], &[]).await;
    }
}

/// The files of `repo` as they are on the disk, as a git tree: what git ignores is left out. Its
/// own index stays as it is.
async fn tree_now(repo: &Repo) -> Result<String, RepoError> {
    let index = aside(repo, "index").await?;
    let own = repo.git(&["rev-parse", "--git-path", "index"], &[]).await?;
    // begun from the real one: git then only reads the files that changed
    let _ = copy_index(&repo.root.join(own.trim()), &index);
    let tree = async {
        git_aside(&repo.root, &["add", "--all"], &index).await?;
        git_aside(&repo.root, &["write-tree"], &index).await
    }
    .await;
    let _ = std::fs::remove_file(&index);
    let _ = std::fs::remove_file(index.with_extension("lock"));
    Ok(tree?.trim().to_owned())
}

/// Copy git's index with its time: a file written in the same moment as the index is read again by
/// git, and that moment is the index file's own.
fn copy_index(from: &Path, to: &Path) -> std::io::Result<()> {
    let at = std::fs::metadata(from)?.modified()?;
    std::fs::copy(from, to)?;
    std::fs::File::options()
        .write(true)
        .open(to)?
        .set_modified(at)
}

/// A file of our own in the repository's git folder, where nothing takes it for a part of the project.
async fn aside(repo: &Repo, what: &str) -> Result<PathBuf, RepoError> {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let dir = repo.git(&["rev-parse", "--absolute-git-dir"], &[]).await?;
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let name = format!("anybot-{what}-{}-{n}", std::process::id());
    Ok(Path::new(dir.trim()).join(name))
}
