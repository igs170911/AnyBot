//! What the sandbox keeps closed (the list the gate makes, FR-gate-18) and the
//! glob matching both the gate and the sandbox use on its patterns. No IO.

use std::path::Path;

/// Paths a command may neither read nor write, as glob patterns with `~` and
/// the work folder filled in.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SandboxRules {
    /// Patterns the sandbox keeps unreadable.
    pub deny_read: Vec<String>,
    /// Patterns the sandbox keeps unwritable (write and delete rules).
    pub deny_write: Vec<String>,
}

/// Whether this system's file names ignore case: `~/.SSH` is `~/.ssh`.
pub const CASE_INSENSITIVE_FS: bool = cfg!(any(target_os = "macos", windows));

/// `path` the way rules are written, with `/` between the names (Windows writes `\`).
pub fn path_text(path: &Path) -> String {
    slashed(&path.to_string_lossy())
}

/// `text` with the `\` of a Windows path as `/`; elsewhere `\` is part of a name and stays.
pub fn slashed(text: &str) -> String {
    if cfg!(windows) {
        text.replace('\\', "/")
    } else {
        text.to_owned()
    }
}

/// A rule's pattern with `{workdir}` and a leading `~` filled in.
pub fn expand_pattern(pattern: &str, home: &Path, work: &Path) -> String {
    let p = slashed(pattern).replace("{workdir}", &path_text(work));
    if p == "~" || p.starts_with("~/") {
        format!("{}{}", path_text(home).trim_end_matches('/'), &p[1..])
    } else {
        p
    }
}

/// Whether `text` matches `pattern`; both are `/`-separated.
pub fn glob_match(pattern: &str, text: &str) -> bool {
    let p: Vec<&str> = pattern.split('/').collect();
    let t: Vec<&str> = text.split('/').collect();
    segments(&p, &t)
}

fn segments(p: &[&str], t: &[&str]) -> bool {
    let Some((first, rest)) = p.split_first() else {
        return t.is_empty();
    };
    if *first == "**" {
        // zero or more folders
        return (0..=t.len()).any(|n| segments(rest, &t[n..]));
    }
    match t.split_first() {
        Some((name, tail)) => name_match(first, name) && segments(rest, tail),
        None => false,
    }
}

/// One name against one pattern segment with `*` and `?`.
pub fn name_match(pattern: &str, name: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let n: Vec<char> = name.chars().collect();
    chars(&p, &n)
}

fn chars(p: &[char], n: &[char]) -> bool {
    match p.split_first() {
        None => n.is_empty(),
        Some(('*', rest)) => (0..=n.len()).any(|k| chars(rest, &n[k..])),
        Some(('?', rest)) => !n.is_empty() && chars(rest, &n[1..]),
        Some((c, rest)) => n.first() == Some(c) && chars(rest, &n[1..]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stars_stay_inside_one_name_and_double_stars_cross_folders() {
        assert!(glob_match("/home/u/.ssh/**", "/home/u/.ssh/id_rsa"));
        assert!(glob_match("/home/u/.ssh/**", "/home/u/.ssh"));
        assert!(glob_match("/home/u/.ssh/**", "/home/u/.ssh/a/b/c"));
        assert!(!glob_match("/home/u/.ssh/**", "/home/u/.sshx/a"));
        assert!(glob_match("**/.env*", "/a/b/.env.local"));
        assert!(glob_match("**/*.pem", "/x.pem"));
        assert!(!glob_match("/a/*", "/a/b/c"));
        assert!(glob_match("/a/*/c", "/a/b/c"));
        assert!(glob_match("id_?sa", "id_rsa"));
        assert!(!glob_match("**/*.key", "/a/key"));
    }

    use proptest::prelude::*;

    fn segment() -> impl Strategy<Value = String> {
        "[a-z.]{1,4}"
    }

    proptest! {
        // INV-glob-1: `dir/**` matches the folder and everything under it at any depth, and
        // never a sibling whose name only starts the same way (`.ssh` against `.sshx`).
        #[test]
        fn a_folder_pattern_covers_everything_below_it_and_nothing_beside_it(
            dir in prop::collection::vec(segment(), 1..4),
            below in prop::collection::vec(segment(), 0..4),
            tail in "[a-z]{1,3}",
        ) {
            let base = format!("/{}", dir.join("/"));
            let pattern = format!("{base}/**");
            let inside = [vec![base.clone()], below.clone()].concat().join("/");
            prop_assert!(glob_match(&pattern, &inside), "{pattern} vs {inside}");
            let beside = format!("{base}{tail}/{}", below.join("/"));
            prop_assert!(!glob_match(&pattern, &beside), "{pattern} vs {beside}");
        }

        // INV-glob-2: a pattern with no wildcard matches exactly itself.
        #[test]
        fn a_pattern_without_wildcards_matches_only_itself(
            a in prop::collection::vec(segment(), 1..4),
            b in prop::collection::vec(segment(), 1..4),
        ) {
            let (a, b) = (format!("/{}", a.join("/")), format!("/{}", b.join("/")));
            prop_assert!(glob_match(&a, &a));
            prop_assert_eq!(glob_match(&a, &b), a == b);
        }
    }
}
