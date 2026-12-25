//! The one way a path the model wrote becomes the real one (FR-files-20,
//! FR-gate-10), used by the permission gate to judge it and by the file tools
//! to open it, so both always look at the same file. Also where a Bot works
//! and where AnyBot keeps its own data.
//!
//! `~` is expanded, a relative path is taken from the work folder, and the
//! parts are walked one by one the way the system does: a link is followed as
//! soon as it is met, so `link/..` goes where `open()` would go, and `.` and
//! `..` are removed. A part that does not exist yet is kept as written.

#[cfg(any(windows, test))]
mod windows;

#[cfg(not(windows))]
use std::path::Component;
use std::path::{Path, PathBuf};

use anybot_store::{Db, ViewCtx};

pub use anybot_core::CASE_INSENSITIVE_FS;

/// The real, absolute path of `raw`: made plain (`windows`), then links and short names (`PROGRA~1`)
/// followed in the part of it that exists.
#[cfg(windows)]
pub fn real_path(raw: &str, home: &Path, work: &Path) -> PathBuf {
    let text = |p: &Path| p.to_string_lossy().into_owned();
    let plain = PathBuf::from(windows::plain(raw, &text(home), &text(work)));
    for dir in plain.ancestors() {
        if let Ok(real) = std::fs::canonicalize(dir) {
            let below = plain.strip_prefix(dir).unwrap_or(Path::new(""));
            let full = text(&real.join(below));
            return PathBuf::from(windows::plain(&full, "", ""));
        }
    }
    plain
}

#[cfg(windows)]
fn resolve(path: &Path) -> PathBuf {
    real_path(&path.to_string_lossy(), path, path)
}

/// The real, absolute path of `raw`.
#[cfg(not(windows))]
pub fn real_path(raw: &str, home: &Path, work: &Path) -> PathBuf {
    let raw = raw.trim();
    let base = if raw == "~" || raw.starts_with("~/") {
        home.join(raw.trim_start_matches('~').trim_start_matches('/'))
    } else if raw.starts_with('/') {
        PathBuf::from(raw)
    } else {
        work.join(raw)
    };
    resolve(&base)
}

/// Walk the components one by one, following a link as soon as one is found.
#[cfg(not(windows))]
fn resolve(path: &Path) -> PathBuf {
    let mut cur = PathBuf::from("/");
    for c in path.components() {
        match c {
            Component::Normal(name) => {
                cur.push(name);
                let is_link = std::fs::symlink_metadata(&cur).is_ok_and(|m| m.is_symlink());
                if is_link && let Ok(real) = std::fs::canonicalize(&cur) {
                    cur = real;
                }
            }
            Component::ParentDir => {
                cur.pop();
            }
            _ => {}
        }
    }
    cur
}

/// `path` as the model sees it: relative to the work folder when inside it.
pub fn shown(work: &Path, path: &Path) -> String {
    match path.strip_prefix(work) {
        Ok(rel) if rel.as_os_str().is_empty() => ".".to_owned(),
        Ok(rel) => rel.display().to_string(),
        Err(_) => path.display().to_string(),
    }
}

/// Whether `path` is `dir` or inside it; on a system whose names ignore case,
/// ignoring case (`fold`).
pub fn inside(path: &Path, dir: &Path, fold: bool) -> bool {
    if !fold {
        return path.starts_with(dir);
    }
    let low = |p: &Path| PathBuf::from(p.to_string_lossy().to_lowercase());
    low(path).starts_with(low(dir))
}

/// The folder in the data folder the skills' files are copied to (FR-skill-2):
/// the one part of it a command may read, to run a trusted skill's scripts
/// (FR-skill-16); nothing in it may be written.
pub const SKILLS_CACHE: &str = "skills-cache";

/// The folder AnyBot keeps its own data in: the database, `master.key`, the
/// certificates. No Bot may read or change it, in any mode (NFR-bot-3).
pub fn data_dir(db: &Db) -> PathBuf {
    let dir = db.path().parent().unwrap_or_else(|| Path::new("."));
    let abs = if dir.is_absolute() {
        dir.to_path_buf()
    } else {
        std::env::current_dir().map_or_else(|_| dir.to_path_buf(), |c| c.join(dir))
    };
    resolve(&abs)
}

/// A folder name made of the Bot's name.
fn folder_name(name: &str) -> String {
    let n: String = name
        .chars()
        .map(|c| {
            let no_name = cfg!(windows) && matches!(c, ':' | '*' | '?' | '"' | '<' | '>' | '|');
            if c == '/' || c == '\\' || c.is_control() || no_name {
                '_'
            } else {
                c
            }
        })
        .collect();
    let n = n.trim().trim_start_matches('.').to_owned();
    if n.is_empty() { "bot".to_owned() } else { n }
}

/// The Bot's work folder (FR-files-1): its `bot.work_dir` setting (a relative
/// one is from `home`), or `~/AnyBot/<name>`. Not created here.
async fn bot_dir(db: &Db, bot_id: i64, home: &Path) -> PathBuf {
    let ctx = ViewCtx {
        bot: Some(bot_id),
        device: None,
    };
    let set = db
        .get_setting("bot.work_dir", ctx)
        .await
        .ok()
        .and_then(|(v, _)| v.as_str().map(|s| s.trim().to_owned()))
        .unwrap_or_default();
    if !set.is_empty() {
        return real_path(&set, home, home);
    }
    let name = match db.get_bot(bot_id).await {
        Ok(Some(b)) => folder_name(&b.name),
        _ => "bot".to_owned(),
    };
    resolve(&home.join("AnyBot").join(name))
}

/// Where a Bot works in a conversation: the project folder of `thread` when it
/// has one, else the Bot's own work folder. The gate, the tools, the sandbox
/// and external agents all ask here, so they mean the same folder (INV-work-1).
/// `None`: no conversation, or a call that runs on another machine.
pub async fn work_dir(db: &Db, bot_id: i64, thread: Option<i64>, home: &Path) -> PathBuf {
    match project_dir(db, thread).await {
        Some(dir) => dir,
        None => bot_dir(db, bot_id, home).await,
    }
}

/// The project folder of `thread`, if it has one.
pub async fn project_dir(db: &Db, thread: Option<i64>) -> Option<PathBuf> {
    let dir = db.thread_project(thread?).await.ok().flatten()?;
    Some(resolve(Path::new(&dir)))
}

/// The folder that `dir` is a git worktree of, the same place inside it; `None` when it is no worktree.
/// Read from the `.git` file git leaves in one (`gitdir: <main>/.git/worktrees/<name>`).
pub fn copied_from(dir: &Path) -> Option<PathBuf> {
    let root = dir.ancestors().find(|d| d.join(".git").exists())?;
    let said = std::fs::read_to_string(root.join(".git")).ok()?;
    let at = Path::new(said.strip_prefix("gitdir:")?.trim());
    let all = at.parent().filter(|p| p.ends_with(".git/worktrees"))?;
    let main = all.parent()?.parent()?;
    let inner = dir.strip_prefix(root).ok()?;
    // written the way every other path is: no `/` at the end
    Some(main.join(inner).components().collect())
}

#[cfg(test)]
mod tests {
    use std::path::Component;

    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = anybot_store::scratch::path("tools-tests", name);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::canonicalize(d).unwrap()
    }

    #[test]
    fn dots_tilde_and_relative_paths_are_resolved() {
        let (home, work) = (Path::new("/h/u"), Path::new("/h/u/AnyBot/B"));
        let p = |raw| real_path(raw, home, work).to_string_lossy().into_owned();
        assert_eq!(p("~/.ssh/id_rsa"), "/h/u/.ssh/id_rsa");
        assert_eq!(p("../../.ssh/k"), "/h/u/.ssh/k");
        assert_eq!(p("a/../../../.ssh/k"), "/h/u/.ssh/k");
        assert_eq!(p("a/./b/../c"), "/h/u/AnyBot/B/a/c");
        assert_eq!(p("/x//y/"), "/x/y");
        assert_eq!(p("~"), "/h/u");
        assert_eq!(p("  ~/.ssh "), "/h/u/.ssh");
        assert_eq!(p("/../../usr/lib/passwd"), "/usr/lib/passwd");
    }

    // FR-gate-10, FR-files-20
    #[cfg(unix)]
    #[test]
    fn links_are_followed_where_the_system_would() {
        let d = dir("link");
        std::fs::create_dir_all(d.join("home/.ssh")).unwrap();
        std::fs::create_dir_all(d.join("work/deep")).unwrap();
        std::os::unix::fs::symlink(d.join("home/.ssh"), d.join("work/keys")).unwrap();
        std::os::unix::fs::symlink(d.join("home/.ssh"), d.join("work/deep/up")).unwrap();
        let (home, work) = (d.join("home"), d.join("work"));
        let ssh = d.join("home/.ssh");
        assert_eq!(real_path("keys/id_rsa", &home, &work), ssh.join("id_rsa"));
        // `..` after a link leaves where the link points, not where it sits
        assert_eq!(real_path("deep/up/../x", &home, &work), d.join("home/x"));
        // a link to a link, and a file not made yet behind a link
        std::os::unix::fs::symlink(work.join("keys"), work.join("again")).unwrap();
        assert_eq!(real_path("again/new", &home, &work), ssh.join("new"));
    }

    #[test]
    fn inside_ignores_case_only_where_names_do() {
        let (p, d) = (Path::new("/Users/u/.SSH/id"), Path::new("/Users/u/.ssh"));
        assert!(!inside(p, d, false));
        assert!(inside(p, d, true));
        assert!(inside(Path::new("/a/b"), Path::new("/a"), false));
        assert!(!inside(Path::new("/ab"), Path::new("/a"), true));
    }

    #[test]
    fn folder_names_cannot_climb() {
        assert_eq!(folder_name("../x"), "_x");
        assert_eq!(folder_name(".."), "bot");
        assert_eq!(folder_name(" 小幫手 "), "小幫手");
    }

    use proptest::prelude::*;

    proptest! {
        // INV-path-1: a Bot's work folder is `~/AnyBot/<name>` with a name made of anything:
        // the name is one plain folder, never empty, hidden or climbing out of `AnyBot`.
        #[test]
        fn a_folder_name_made_of_any_name_is_one_plain_folder(name in ".{0,30}") {
            let n = folder_name(&name);
            prop_assert!(!n.is_empty() && !n.starts_with('.'));
            prop_assert!(!n.contains(['/', '\\']) && !n.chars().any(char::is_control));
            let dir = Path::new("/h/u/AnyBot").join(&n);
            prop_assert_eq!(dir.parent(), Some(Path::new("/h/u/AnyBot")));
            prop_assert!(matches!(Path::new(&n).components().next_back(), Some(Component::Normal(_))));
        }

        // INV-path-2: whatever the model writes as a path, the real path is absolute and
        // has no `.` or `..` left (so the gate and the tool judge the same plain path).
        #[test]
        fn a_resolved_path_is_absolute_and_plain(raw in "[a-z./~ -]{0,24}") {
            let got = real_path(&raw, Path::new("/nonexistent-home/u"), Path::new("/nonexistent-home/u/AnyBot/B"));
            prop_assert!(got.is_absolute());
            prop_assert!(got.components().all(|c| matches!(c, Component::RootDir | Component::Normal(_))));
        }

        // INV-path-3: a relative path that never climbs (`..`) stays inside the work folder.
        #[test]
        fn a_path_that_does_not_climb_stays_in_the_work_folder(parts in prop::collection::vec("[a-z]{1,5}", 0..6)) {
            let work = Path::new("/nonexistent-home/u/AnyBot/B");
            let got = real_path(&parts.join("/"), Path::new("/nonexistent-home/u"), work);
            prop_assert!(inside(&got, work, false), "{got:?}");
        }
    }
}
