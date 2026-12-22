//! Scratch folders for tests under the workspace `target/`: removed when the thread that made them ends, kept (only the newest few) when that thread panicked.
//!
//! Each Rust test runs on its own thread, so "the thread ends" is "the test is over".
//! A panic hook marks the thread as failed; its folders then stay for debugging, with a
//! `.failed-test` mark, and only the newest [`KEEP`] marked folders of a group are kept.
//! Folders left by a killed test run are swept by `scripts/clean-scratch.sh` after a day.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::sync::Once;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::SystemTime;

/// How many failed folders a group keeps.
pub const KEEP: usize = 5;
const MARK: &str = ".failed-test";

static COUNTER: AtomicU32 = AtomicU32::new(0);
static HOOK: Once = Once::new();

/// The folders this thread made, and whether it panicked.
struct Made {
    failed: Cell<bool>,
    dirs: RefCell<Vec<PathBuf>>,
}

impl Drop for Made {
    fn drop(&mut self) {
        let dirs = std::mem::take(self.dirs.get_mut());
        for d in &dirs {
            if self.failed.get() {
                keep(d);
            } else if d.is_dir() {
                let _ = std::fs::remove_dir_all(d);
            } else {
                let _ = std::fs::remove_file(d);
            }
        }
    }
}

thread_local! {
    static MADE: Made = const {
        Made { failed: Cell::new(false), dirs: RefCell::new(Vec::new()) }
    };
}

/// `target/<group>` of this workspace.
pub fn root(group: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .join(group)
}

/// A fresh, unique path `target/<group>/<name>-<pid>-<n>` (not created), removed when this thread ends.
pub fn path(group: &str, name: &str) -> PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let p = root(group).join(format!("{name}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    track(&p);
    p
}

/// Time goes by for what `db` keeps for a while only: attachments, temporary
/// files, events, and deleted Bots and skills are all `ms` older.
pub async fn older(db: &crate::Db, ms: i64) -> crate::Result<()> {
    db.write(move |c| {
        for (table, column) in [
            ("attachments", "created_ms"),
            ("files", "created_ms"),
            ("events", "at_ms"),
            ("bots", "deleted_ms"),
            ("skills", "deleted_ms"),
        ] {
            let sql = format!("UPDATE {table} SET {column} = {column} - ?1");
            c.execute(&sql, [ms])?;
        }
        Ok(())
    })
    .await
}

/// Like [`path`], and the folder is created.
pub fn dir(group: &str, name: &str) -> PathBuf {
    let p = path(group, name);
    let _ = std::fs::create_dir_all(&p);
    p
}

/// Remove `path` (a folder or a file) when this thread ends, or keep it if the thread panicked.
pub fn track(path: &Path) {
    HOOK.call_once(|| {
        let before = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let _ = MADE.try_with(|m| m.failed.set(true));
            before(info);
        }));
    });
    let _ = MADE.try_with(|m| m.dirs.borrow_mut().push(path.to_path_buf()));
}

/// Mark a failed test's folder and drop the older marked folders next to it.
fn keep(dir: &Path) {
    if !dir.is_dir() {
        return;
    }
    let _ = std::fs::write(dir.join(MARK), "");
    if let Some(parent) = dir.parent() {
        prune(parent, KEEP);
    }
}

/// Keep only the newest `keep` marked folders in `parent`.
fn prune(parent: &Path, keep: usize) {
    let Ok(entries) = std::fs::read_dir(parent) else {
        return;
    };
    let mut marked: Vec<(SystemTime, PathBuf)> = entries
        .flatten()
        .filter_map(|e| {
            let when = e.path().join(MARK).metadata().ok()?.modified().ok()?;
            Some((when, e.path()))
        })
        .collect();
    marked.sort_by(|a, b| b.cmp(a));
    for (_, p) in marked.into_iter().skip(keep) {
        let _ = std::fs::remove_dir_all(p);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_is_removed_when_its_thread_ends() {
        let made = std::thread::spawn(|| {
            let d = dir("store-tests", "scratch-ok");
            std::fs::write(d.join("a"), "x").unwrap();
            assert!(d.is_dir());
            d
        })
        .join()
        .unwrap();
        assert!(!made.exists());
        let file = std::thread::spawn(|| {
            let f = path("store-tests", "scratch-file");
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(&f, "x").unwrap();
            f
        })
        .join()
        .unwrap();
        assert!(!file.exists());
    }

    #[test]
    fn a_path_is_unique_and_not_created() {
        let (a, b) = (path("store-tests", "same"), path("store-tests", "same"));
        assert_ne!(a, b);
        assert!(!a.exists());
    }

    #[test]
    fn a_failed_thread_keeps_its_folder_and_only_the_newest_few() {
        let group = format!("store-tests/scratch-fail-{}", std::process::id());
        let g = group.clone();
        let kept = std::thread::spawn(move || {
            let d = dir(&g, "boom");
            assert!(d.is_dir());
            std::panic::panic_any(d);
        })
        .join()
        .unwrap_err()
        .downcast::<PathBuf>()
        .unwrap();
        assert!(kept.join(MARK).is_file());
        let parent = root(&group);
        for i in 0..KEEP + 2 {
            let d = parent.join(format!("old-{i}"));
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join(MARK), "").unwrap();
        }
        prune(&parent, 2);
        assert_eq!(std::fs::read_dir(&parent).unwrap().count(), 2);
        std::fs::remove_dir_all(parent).unwrap();
    }
}
