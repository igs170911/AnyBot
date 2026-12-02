//! Turning a path the model wrote into the real one (FR-gate-10): `~`
//! expanded, relative paths from the work folder, `.` and `..` removed and
//! symbolic links followed, even when the file does not exist yet.

use std::path::{Component, Path, PathBuf};

/// The real, absolute path of `raw`.
pub(super) fn real_path(raw: &str, home: &Path, work: &Path) -> String {
    let base = if raw == "~" || raw.starts_with("~/") {
        home.join(raw.trim_start_matches('~').trim_start_matches('/'))
    } else if raw.starts_with('/') {
        PathBuf::from(raw)
    } else {
        work.join(raw)
    };
    resolve(&base).to_string_lossy().into_owned()
}

/// Walk the components one by one, following a link as soon as one is found,
/// so that `link/..` goes where the system would go.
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

/// A pattern of a rule with `~` and `{workdir}` filled in.
pub(super) fn expand_pattern(pattern: &str, home: &Path, work: &Path) -> String {
    let p = pattern.replace("{workdir}", &work.to_string_lossy());
    if p == "~" || p.starts_with("~/") {
        format!(
            "{}{}",
            home.to_string_lossy().trim_end_matches('/'),
            &p[1..]
        )
    } else {
        p
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/gate-tests")
            .join(format!("{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::canonicalize(d).unwrap()
    }

    #[test]
    fn dots_tilde_and_relative_paths_are_resolved() {
        let (home, work) = (Path::new("/h/u"), Path::new("/h/u/AnyBot/B"));
        assert_eq!(real_path("~/.ssh/id_rsa", home, work), "/h/u/.ssh/id_rsa");
        assert_eq!(real_path("../../.ssh/k", home, work), "/h/u/.ssh/k");
        assert_eq!(real_path("a/./b/../c", home, work), "/h/u/AnyBot/B/a/c");
        assert_eq!(real_path("/x//y/", home, work), "/x/y");
        assert_eq!(real_path("~", home, work), "/h/u");
    }

    #[test]
    fn a_link_into_a_private_folder_is_followed() {
        let d = dir("link");
        std::fs::create_dir_all(d.join("secret")).unwrap();
        std::os::unix::fs::symlink(d.join("secret"), d.join("shortcut")).unwrap();
        let got = real_path("shortcut/id_rsa", &d, &d);
        assert_eq!(got, d.join("secret/id_rsa").to_string_lossy());
        let up = real_path("shortcut/../x", &d, &d);
        assert_eq!(up, d.join("x").to_string_lossy());
    }

    #[test]
    fn patterns_get_home_and_work_folder() {
        let (home, work) = (Path::new("/h/u"), Path::new("/h/u/AnyBot/B"));
        assert_eq!(expand_pattern("~/.ssh/**", home, work), "/h/u/.ssh/**");
        assert_eq!(
            expand_pattern("{workdir}/**", home, work),
            "/h/u/AnyBot/B/**"
        );
        assert_eq!(expand_pattern("**/.env*", home, work), "**/.env*");
    }
}
