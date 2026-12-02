//! From gate patterns to real paths. Landlock names paths, not patterns, so a
//! pattern is turned into the paths that exist now.
//!
//! * No wildcard, or a wildcard only in the last part as `**` (`dir/**`): the
//!   path (a folder stands for everything under it).
//! * Wildcards elsewhere (`**/.env*`, `~/x/*.pem`): the folder before the first
//!   wildcard is searched, or the work folder and the home folder when the
//!   pattern begins with one. The search is bounded ([`BUDGET`] entries, no
//!   links followed, [`SKIPPED`] folders left out) to stay fast, so a match
//!   deep in a huge tree, or made after the command started, is not covered.
//!   That limit is the price of a file-name pattern in a sandbox that cannot
//!   match patterns; the gate still blocks the Bot's own file tools there.

use std::path::{Path, PathBuf};

use anybot_core::glob_match;

/// Entries looked at over all wildcard patterns of one command.
pub const BUDGET: usize = 6000;
/// Folders that are never searched (big, and never where a secret file is kept on purpose).
const SKIPPED: &[&str] = &[
    "node_modules",
    "target",
    ".cache",
    ".git",
    ".npm",
    ".cargo",
    ".rustup",
    "proc",
    "sys",
    "dev",
];

fn is_wild(part: &str) -> bool {
    part.contains(['*', '?'])
}

/// The folder before the first wildcard, and whether anything but a closing
/// `**` follows it.
fn split(pattern: &str) -> (PathBuf, bool) {
    let parts: Vec<&str> = pattern.split('/').collect();
    let first = parts.iter().position(|p| is_wild(p)).unwrap_or(parts.len());
    let prefix = parts[..first].join("/");
    let rest = &parts[first..];
    let prefix = if prefix.is_empty() && pattern.starts_with('/') {
        "/".to_owned()
    } else {
        prefix
    };
    let needs_search = !(rest.is_empty() || rest == ["**"]);
    (PathBuf::from(prefix), needs_search)
}

/// The paths `patterns` name now. `search` is where patterns that start with
/// a wildcard are looked for.
pub fn paths(patterns: &[String], search: &[PathBuf]) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    let mut left = BUDGET;
    for pattern in patterns {
        let (prefix, needs_search) = split(pattern);
        if !needs_search {
            if !prefix.as_os_str().is_empty() {
                out.push(prefix);
            }
            continue;
        }
        let roots: Vec<PathBuf> = if prefix.as_os_str().is_empty() || prefix == Path::new("/") {
            search.to_vec()
        } else {
            vec![prefix]
        };
        let mut done: Vec<&PathBuf> = Vec::new();
        for root in &roots {
            if done.iter().any(|d| root.starts_with(d)) {
                continue;
            }
            walk(root, pattern, &mut left, &mut out);
            done.push(root);
        }
    }
    out.sort();
    out.dedup();
    out
}

/// Look under `root` for paths matching `pattern`.
fn walk(root: &Path, pattern: &str, left: &mut usize, out: &mut Vec<PathBuf>) {
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for e in entries.flatten() {
            if *left == 0 {
                return;
            }
            *left -= 1;
            let path = e.path();
            let Ok(kind) = e.file_type() else { continue };
            if glob_match(pattern, &path.to_string_lossy()) {
                out.push(path);
                continue;
            }
            let name = e.file_name();
            let skipped = SKIPPED.iter().any(|s| name == *s);
            if kind.is_dir() && !kind.is_symlink() && !skipped {
                stack.push(path);
            }
        }
    }
}

#[cfg(test)]
#[path = "expand_tests.rs"]
mod tests;
