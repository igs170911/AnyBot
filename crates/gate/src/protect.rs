//! Places no rule and no mode opens (#294, with #281): AnyBot's own data
//! folder (its database, keys and the rules themselves) for anything but
//! reading the skills' cache (to run a trusted skill's scripts), and,
//! for writing, the shell's startup files, `~/.ssh`, and a repository's
//! `.git/hooks` and `.git/config`, which would make code run later. Reading
//! these is left to the rules. The gate blocks every path a call names; a
//! program that writes them by itself (`git config`) is not seen.

use std::path::Path;

use anybot_tools::paths::{CASE_INSENSITIVE_FS, inside};

use super::extract::{Action, Where};

/// Startup files in the home folder.
const STARTUP: &[&str] = &[
    ".bashrc",
    ".bash_profile",
    ".bash_login",
    ".bash_logout",
    ".profile",
    ".zshrc",
    ".zshenv",
    ".zprofile",
    ".zlogin",
    ".zlogout",
    ".kshrc",
    ".cshrc",
    ".tcshrc",
    ".login",
];
/// Folders in the home folder nothing may be written into.
const CLOSED_DIRS: &[&str] = &[".ssh", ".config/fish"];

/// Whether `path` (real, absolute) may never be written, whatever the rules say.
pub fn closed_for_writing(path: &str, home: &Path, fold: bool) -> bool {
    let p = Path::new(path);
    let home_file = |name: &str| {
        let f = home.join(name);
        if fold {
            path.to_lowercase() == f.to_string_lossy().to_lowercase()
        } else {
            p == f
        }
    };
    if STARTUP.iter().any(|n| home_file(n)) {
        return true;
    }
    if CLOSED_DIRS.iter().any(|d| inside(p, &home.join(d), fold)) {
        return true;
    }
    let text = if fold {
        path.to_lowercase()
    } else {
        path.to_owned()
    };
    text.contains("/.git/hooks/") || text.ends_with("/.git/hooks") || text.ends_with("/.git/config")
}

/// Whether `a` touches a protected place: AnyBot's own data, or a write to
/// a place [`closed_for_writing`].
pub fn protected(a: &Action, at: &Where<'_>) -> bool {
    if a.category != "file" {
        return false;
    }
    if at.is_own(&a.target) {
        // the skills' scripts are read to be run (FR-skill-16); nothing else in it, and no writing
        return !(a.action == "read" && at.is_skills_cache(&a.target));
    }
    matches!(a.action, "write" | "delete")
        && closed_for_writing(&a.target, at.home, CASE_INSENSITIVE_FS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_files_ssh_and_git_hooks_are_closed_for_writing() {
        let home = Path::new("/h/u");
        for p in [
            "/h/u/.bashrc",
            "/h/u/.zshrc",
            "/h/u/.profile",
            "/h/u/.ssh/authorized_keys",
            "/h/u/.ssh",
            "/h/u/.config/fish/config.fish",
            "/h/u/AnyBot/B/.git/hooks/pre-commit",
            "/h/u/AnyBot/B/.git/hooks",
            "/srv/repo/.git/config",
        ] {
            assert!(closed_for_writing(p, home, false), "{p}");
        }
        for p in [
            "/h/u/AnyBot/B/.bashrc",
            "/h/u/.bashrc.bak",
            "/h/u/.sshx/a",
            "/h/u/AnyBot/B/.git/HEAD",
            "/h/u/AnyBot/B/.github/hooks/x",
            "/h/u/AnyBot/B/git/config",
        ] {
            assert!(!closed_for_writing(p, home, false), "{p}");
        }
    }

    #[test]
    fn where_names_ignore_case_so_does_the_list() {
        let home = Path::new("/Users/u");
        assert!(closed_for_writing("/Users/u/.BASHRC", home, true));
        assert!(closed_for_writing("/Users/u/.SSH/x", home, true));
        assert!(closed_for_writing("/r/.GIT/Hooks/pre-push", home, true));
        assert!(!closed_for_writing("/Users/u/.BASHRC", home, false));
    }
}
