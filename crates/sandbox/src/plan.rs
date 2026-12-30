//! What a sandboxed command is allowed, as a list for Landlock.
//!
//! Landlock only allows ("this path and everything under it"); it has no "but
//! not that". So the denied paths are left out of what is allowed: every entry
//! along the way to a denied path is allowed one by one, the denied one is
//! skipped. Reading: everything but the paths that may not be read (names can be
//! listed everywhere, contents not). Writing: the same for the paths that may
//! not be written. What follows from allowing only:
//!
//! * In a folder on the way to a denied path (the home folder for `~/.ssh`)
//!   nothing new can be made at its top level; its other folders are fine.
//! * Links are not followed when walking; what they point at is allowed on its own path.
//! * The work folder is allowed as a whole, unless a denied path is in it or
//!   around it; then it is allowed entry by entry like the rest.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// What one path may be used for (it covers everything under it).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Grant {
    /// Read files and run programs.
    pub read: bool,
    /// Write, make, remove, rename.
    pub write: bool,
    /// List names only.
    pub list: bool,
    /// A folder (anything else is a file).
    pub dir: bool,
}

/// The path as the kernel sees it (links resolved), also for one that is not there yet.
fn real(p: &Path) -> PathBuf {
    if let Ok(r) = std::fs::canonicalize(p) {
        return r;
    }
    match (p.parent(), p.file_name()) {
        (Some(parent), Some(name)) if parent != p => real(parent).join(name),
        _ => p.to_path_buf(),
    }
}

/// Grant everything under `dir` except `avoid`: an entry that is not on the
/// way to an avoided path as a whole, one that is entry by entry.
fn around(dir: &Path, avoid: &[PathBuf], grant: &mut dyn FnMut(PathBuf, bool)) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        let Ok(kind) = e.file_type() else { continue };
        if kind.is_symlink() || avoid.contains(&p) {
            continue;
        }
        if kind.is_dir() && avoid.iter().any(|a| a.starts_with(&p)) {
            around(&p, avoid, grant);
        } else {
            grant(p, kind.is_dir());
        }
    }
}

/// The allowed list: every path with what it may be used for.
pub fn plan(no_read: &[PathBuf], no_write: &[PathBuf], work: &Path) -> Vec<(PathBuf, Grant)> {
    let no_read: Vec<PathBuf> = no_read.iter().map(|p| real(p)).collect();
    let no_write: Vec<PathBuf> = no_write.iter().map(|p| real(p)).collect();
    let work = real(work);
    let related = |d: &PathBuf| d.starts_with(&work) || work.starts_with(d);
    let whole = work.is_dir() && !no_read.iter().chain(&no_write).any(related);
    let mut rules: BTreeMap<PathBuf, Grant> = BTreeMap::new();
    let mut add = |p: PathBuf, dir: bool, f: fn(&mut Grant)| {
        let g = rules.entry(p).or_default();
        g.dir = dir;
        f(g);
    };
    add(PathBuf::from("/"), true, |g| g.list = true);
    around(Path::new("/"), &no_read, &mut |p, d| {
        add(p, d, |g| g.read = true);
    });
    around(Path::new("/"), &no_write, &mut |p, d| {
        add(p, d, |g| g.write = true);
    });
    if whole {
        add(work, true, |g| (g.read, g.write) = (true, true));
    }
    rules.into_iter().collect()
}

/// The allowed list of the box: reading as in [`plan`]; writing only in `work` and `places`
/// (those that are there), and of these not what may not be written.
#[cfg(target_os = "linux")]
pub fn boxed(
    no_read: &[PathBuf],
    no_write: &[PathBuf],
    work: &Path,
    places: &[PathBuf],
) -> Vec<(PathBuf, Grant)> {
    let no_write: Vec<PathBuf> = no_write.iter().map(|p| real(p)).collect();
    let mut rules: BTreeMap<PathBuf, Grant> = plan(no_read, &no_write, work)
        .into_iter()
        .map(|(p, g)| (p, Grant { write: false, ..g }))
        .collect();
    let mut open = |p: PathBuf, dir: bool| {
        let g = rules.entry(p).or_default();
        (g.dir, g.write) = (dir, true);
    };
    for place in std::iter::once(work).chain(places.iter().map(PathBuf::as_path)) {
        // (Not there: nothing to allow.)
        let Ok(place) = std::fs::canonicalize(place) else {
            continue;
        };
        if no_write.iter().any(|d| place.starts_with(d)) {
            continue;
        }
        if place.is_dir() && no_write.iter().any(|d| d.starts_with(&place)) {
            around(&place, &no_write, &mut open);
        } else {
            let dir = place.is_dir();
            open(place, dir);
        }
    }
    rules.into_iter().collect()
}

#[cfg(test)]
#[path = "plan_tests.rs"]
mod tests;
