//! One project's snapshots: a git store of our own beside AnyBot's data, with the project as its work tree.
//! The project's own `.git` is never written, and none of its settings, filters or hooks is used.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

use super::KeepError;

/// A new or changed file larger than this is not kept.
pub(super) const MAX_FILE: u64 = 20 * 1024 * 1024;
/// New and changed files of one snapshot, at most: more means a folder that is no project.
const MAX_FILES: usize = 50_000;
/// Their size together, at most.
const MAX_BYTES: u64 = 2 * 1024 * 1024 * 1024;
/// One git command may take this long.
const WAIT: Duration = Duration::from_secs(120);
/// How often a git that lost its place to `gc` is run, at most.
const TRIES: u32 = 5;
/// What git says when `gc` took away the folder it had just made to write an object in.
const FOLDER_GONE: &str = "unable to create temporary file: No such file or directory";
/// Snapshots are kept this many days.
const DAYS: u64 = 30;

/// Bytes stay as they are: no line ending is changed, no filter of the project runs.
const ATTRIBUTES: &str = "* -text -filter -ident -eol -working-tree-encoding\n";

/// Of the surroundings AnyBot was started in, what would send git elsewhere.
const FOREIGN: [&str; 10] = [
    "GIT_OBJECT_DIRECTORY",
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_NAMESPACE",
    "GIT_COMMON_DIR",
    "GIT_CONFIG_PARAMETERS",
    "GIT_CONFIG_COUNT",
    "GIT_LITERAL_PATHSPECS",
    "GIT_EXTERNAL_DIFF",
    "GIT_DIFF_OPTS",
    "GIT_PREFIX",
];

/// A snapshot: the files as they were, and what could not be kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Kept {
    pub tree: String,
    pub skipped: Vec<String>,
}

/// Changed names, sorted by what happens to them.
#[derive(Debug, Default)]
struct Sorted {
    add: Vec<String>,
    /// No longer in the snapshot, though the file is there (it grew too large).
    drop: Vec<String>,
    skipped: Vec<String>,
}

/// The store of one project.
#[derive(Debug, Clone)]
pub(super) struct Store {
    dir: PathBuf,
    /// The work tree: the repository the project is in, so its `.gitignore` counts, else the project.
    root: PathBuf,
    /// The project inside `root`, with a `/` at the end; empty when it is the root.
    prefix: String,
}

impl Store {
    /// The store of `project` (a real path) below `base`.
    pub async fn of(base: &Path, project: &Path) -> Self {
        let root = project.ancestors().find(|d| d.join(".git").exists());
        let around = Self::at(base, root.unwrap_or(project), project);
        if around.prefix.is_empty() || around.ready().await.is_err() {
            return around;
        }
        // a repository that ignores the whole project says nothing about the files in it
        let args = ["check-ignore", "-z", "--no-index", "--stdin"];
        let name = joined(std::slice::from_ref(&around.prefix));
        match around.git(&args, Some(name), None).await {
            Ok(_) => Self::at(base, project, project),
            Err(_) => around,
        }
    }

    fn at(base: &Path, root: &Path, project: &Path) -> Self {
        let inner = project.strip_prefix(root).unwrap_or(Path::new(""));
        let mut prefix = inner
            .components()
            .map(|c| c.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/");
        if !prefix.is_empty() {
            prefix.push('/');
        }
        let key = format!("{}\0{prefix}", root.display());
        let name: String = Sha256::digest(key.as_bytes())
            .iter()
            .take(16)
            .map(|b| format!("{b:02x}"))
            .collect();
        Self {
            dir: base.join(name),
            root: root.to_path_buf(),
            prefix,
        }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// A path git named, from the project.
    pub fn short<'a>(&self, path: &'a str) -> &'a str {
        path.strip_prefix(self.prefix.as_str()).unwrap_or(path)
    }

    /// Where a path git named is on the disk.
    pub fn on_disk(&self, full: &str) -> PathBuf {
        self.root.join(full)
    }

    /// Run git on this store with `index`; what it printed, or why it did not work.
    /// [`Self::pack`] may run beside it, and can take away a folder it is about to write in: then it runs again.
    pub async fn git(
        &self,
        args: &[&str],
        input: Option<Vec<u8>>,
        index: Option<&Path>,
    ) -> Result<Vec<u8>, KeepError> {
        for _ in 1..TRIES {
            match self.git_once(args, input.clone(), index).await {
                Err(KeepError::Failed(why)) if why.contains(FOLDER_GONE) => {}
                done => return done,
            }
        }
        self.git_once(args, input, index).await
    }

    async fn git_once(
        &self,
        args: &[&str],
        input: Option<Vec<u8>>,
        index: Option<&Path>,
    ) -> Result<Vec<u8>, KeepError> {
        let mut c = Command::new("git");
        c.current_dir(&self.root)
            .env("GIT_DIR", &self.dir)
            .env("GIT_WORK_TREE", &self.root)
            .env("GIT_INDEX_FILE", index.unwrap_or(&self.dir.join("index")));
        c.args([
            "-c",
            "core.bare=false",
            "-c",
            "core.precomposeunicode=false",
        ]);
        // what the person keeps out of this repository without writing it in .gitignore
        let exclude = self.root.join(".git/info/exclude");
        if exclude.is_file() {
            c.arg("-c")
                .arg(format!("core.excludesFile={}", exclude.display()));
        }
        run(c, args, input).await
    }

    /// Make the store if there is none.
    async fn ready(&self) -> Result<(), KeepError> {
        if self.dir.join("info/attributes").is_file() {
            return Ok(());
        }
        std::fs::create_dir_all(&self.dir).map_err(KeepError::io)?;
        only_ours(&self.dir)?;
        let mut c = Command::new("git");
        c.current_dir(&self.dir).env_remove("GIT_DIR");
        c.env_remove("GIT_WORK_TREE").env_remove("GIT_INDEX_FILE");
        run(c, &["init", "-q", "--bare", "--template=", "."], None).await?;
        std::fs::create_dir_all(self.dir.join("info")).map_err(KeepError::io)?;
        std::fs::write(self.dir.join("info/attributes"), ATTRIBUTES).map_err(KeepError::io)
    }

    /// The project as it is now. Held for [`DAYS`] days with `hold`; otherwise only to compare with.
    pub async fn take(&self, hold: bool) -> Result<Kept, KeepError> {
        self.ready().await?;
        // left by a git that was killed; nobody else holds this store now
        let _ = std::fs::remove_file(self.dir.join("index.lock"));
        let mut args = vec!["ls-files", "-z", "-o", "-m", "-d", "--exclude-standard"];
        let only = format!(":(literal){}", self.prefix);
        if !self.prefix.is_empty() {
            args.extend(["--", only.as_str()]);
        }
        let listed = self.git(&args, None, None).await?;
        let names: BTreeSet<Vec<u8>> = listed
            .split(|b| *b == 0)
            .filter(|n| !n.is_empty())
            .map(<[u8]>::to_vec)
            .collect();
        let Sorted { add, drop, skipped } = self.sorted(names)?;
        if !drop.is_empty() {
            let args = ["update-index", "-z", "--force-remove", "--stdin"];
            self.git(&args, Some(joined(&drop)), None).await?;
        }
        if !add.is_empty() {
            let args = [
                "update-index",
                "-z",
                "--add",
                "--remove",
                "--replace",
                "--stdin",
            ];
            self.git(&args, Some(joined(&add)), None).await?;
        }
        let tree = self.tree_of(None).await?;
        if hold {
            let day = today();
            let name = format!("refs/keep/{day}/{tree}");
            self.git(&["update-ref", &name, &tree], None, None).await?;
        }
        Ok(Kept { tree, skipped })
    }

    /// The tree an index holds.
    pub async fn tree_of(&self, index: Option<&Path>) -> Result<String, KeepError> {
        let out = self.git(&["write-tree"], None, index).await?;
        Ok(String::from_utf8_lossy(&out).trim().to_owned())
    }

    /// Sort the changed names into what goes into the snapshot and what cannot.
    fn sorted(&self, names: BTreeSet<Vec<u8>>) -> Result<Sorted, KeepError> {
        if names.len() > MAX_FILES {
            return Err(KeepError::TooBig);
        }
        let (mut out, mut bytes) = (Sorted::default(), 0);
        for name in names {
            let name = match String::from_utf8(name) {
                Ok(n) => n,
                Err(e) => {
                    let shown = String::from_utf8_lossy(e.as_bytes()).into_owned();
                    out.skipped.push(self.short(&shown).to_owned());
                    continue;
                }
            };
            // a repository inside the project has a history of its own
            if name.ends_with('/') {
                out.skipped.push(self.short(&name).to_owned());
                continue;
            }
            let path = self.on_disk(&name);
            match std::fs::symlink_metadata(&path) {
                Ok(m) if m.is_file() => {
                    if m.len() > MAX_FILE || std::fs::File::open(&path).is_err() {
                        out.skipped.push(self.short(&name).to_owned());
                        out.drop.push(name);
                        continue;
                    }
                    bytes += m.len();
                }
                // git takes a gone file out of the snapshot and keeps a link as a link
                _ => {}
            }
            out.add.push(name);
        }
        if bytes > MAX_BYTES {
            return Err(KeepError::TooBig);
        }
        Ok(out)
    }

    /// Whether the snapshot `tree` is (still) here.
    pub async fn has(&self, tree: &str) -> bool {
        self.dir.is_dir()
            && self
                .git(&["cat-file", "-e", &format!("{tree}^{{tree}}")], None, None)
                .await
                .is_ok()
    }

    /// Once a day: let go of old snapshots, here and of projects nobody works in any more.
    /// Returns whether there was something to do, for the caller to call [`Self::pack`].
    pub async fn tidy(&self) -> Result<bool, KeepError> {
        let mark = self.dir.join("day");
        let day = today();
        if std::fs::read_to_string(&mark).is_ok_and(|d| d == day.to_string()) {
            return Ok(false);
        }
        std::fs::write(&mark, day.to_string()).map_err(KeepError::io)?;
        let refs = self
            .git(
                &["for-each-ref", "--format=%(refname)", "refs/keep"],
                None,
                None,
            )
            .await?;
        let mut gone = Vec::new();
        for name in String::from_utf8_lossy(&refs).lines() {
            let made = name.split('/').nth(2).and_then(|d| d.parse::<u64>().ok());
            if made.is_some_and(|d| d + DAYS < day) {
                gone.extend(format!("delete {name}\n").into_bytes());
            }
        }
        if !gone.is_empty() {
            self.git(&["update-ref", "--stdin"], Some(gone), None)
                .await?;
        }
        if let Some(base) = self.dir.parent() {
            forget_unused(base, day);
        }
        Ok(true)
    }

    /// Make the store small; safe beside anything else that uses it ([`Self::git`] runs again where it has to).
    pub async fn pack(&self) {
        let _ = self
            .git(&["gc", "-q", "--prune=2.hours.ago"], None, None)
            .await;
    }
}

/// Names as git reads them from its input.
pub(super) fn joined(names: &[String]) -> Vec<u8> {
    names
        .iter()
        .flat_map(|n| [n.as_bytes(), b"\0"].concat())
        .collect()
}

fn today() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() / 86_400)
}

/// Delete the stores whose last day of use is too long ago.
fn forget_unused(base: &Path, day: u64) {
    for entry in std::fs::read_dir(base).into_iter().flatten().flatten() {
        let used = std::fs::read_to_string(entry.path().join("day"))
            .ok()
            .and_then(|d| d.parse::<u64>().ok());
        if used.is_some_and(|d| d + DAYS < day) {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

/// What is kept may hold what others on this computer should not read.
fn only_ours(dir: &Path) -> Result<(), KeepError> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::Permissions::from_mode(0o700);
        std::fs::set_permissions(dir, mode).map_err(KeepError::io)?;
    }
    #[cfg(not(unix))]
    let _ = dir;
    Ok(())
}

async fn run(mut c: Command, args: &[&str], input: Option<Vec<u8>>) -> Result<Vec<u8>, KeepError> {
    for name in FOREIGN {
        c.env_remove(name);
    }
    let nothing = if cfg!(windows) { "NUL" } else { "/dev/null" };
    c.env("GIT_CONFIG_GLOBAL", nothing)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("LC_ALL", "C")
        .args(args)
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    let mut child = c.spawn().map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => KeepError::NoGit,
        _ => KeepError::io(e),
    })?;
    let stdin = child.stdin.take();
    let write = async {
        if let (Some(mut pipe), Some(bytes)) = (stdin, input) {
            // a git that stops early says why itself
            let _ = pipe.write_all(&bytes).await;
        }
    };
    let both = async { tokio::join!(write, child.wait_with_output()).1 };
    let out = tokio::time::timeout(WAIT, both)
        .await
        .map_err(|_| KeepError::Failed("timed out".into()))?
        .map_err(KeepError::io)?;
    if out.status.success() {
        return Ok(out.stdout);
    }
    let said = String::from_utf8_lossy(&out.stderr);
    Err(KeepError::Failed(said.trim().chars().take(300).collect()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_are_told_from_the_project_and_each_project_has_a_store_of_its_own() {
        let (base, root) = (Path::new("/data"), Path::new("/code"));
        let one = Store::at(base, root, Path::new("/code/apps/one"));
        let two = Store::at(base, root, Path::new("/code/apps/two"));
        assert_eq!(one.short("apps/one/src/a.rs"), "src/a.rs");
        assert_eq!(one.on_disk("apps/one/a"), Path::new("/code/apps/one/a"));
        assert_ne!(one.dir(), two.dir());
        let whole = Store::at(base, root, root);
        assert_eq!(whole.short("apps/one/a"), "apps/one/a");
        assert_eq!(whole.dir().parent(), Some(base));
    }

    #[tokio::test]
    async fn what_git_says_when_it_fails_is_passed_on() {
        let dir = anybot_store::scratch::path("files-tests", "keep-git-fails");
        std::fs::create_dir_all(&dir).unwrap();
        let mut c = Command::new("git");
        c.current_dir(&dir);
        let got = run(c, &["no-such-command"], None).await;
        assert!(matches!(got, Err(KeepError::Failed(s)) if s.contains("no-such-command")));
        let gone = Command::new(dir.join("no-git"));
        assert_eq!(run(gone, &[], None).await, Err(KeepError::NoGit));
    }
}
