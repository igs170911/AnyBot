//! Glob matching for rule targets: `*` and `?` inside one name, `**` for any
//! number of folders (also none, so `dir/**` matches `dir` itself).

/// Whether `text` matches `pattern`; both are `/`-separated.
pub(super) fn glob_match(pattern: &str, text: &str) -> bool {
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
pub(super) fn name_match(pattern: &str, name: &str) -> bool {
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
}
