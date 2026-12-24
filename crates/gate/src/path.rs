//! Paths for the rules: the model's path made real with the resolver the
//! file tools use ([`anybot_tools::paths`]), and a rule's pattern with `~` and
//! `{workdir}` filled in.

use std::path::Path;

/// The real, absolute path of `raw`, as text.
pub(super) fn real_path(raw: &str, home: &Path, work: &Path) -> String {
    anybot_core::path_text(&anybot_tools::paths::real_path(raw, home, work))
}

pub(super) use anybot_core::expand_pattern;

#[cfg(test)]
mod tests {
    use super::*;

    // FR-gate-10, FR-files-20
    #[test]
    fn the_gate_resolves_like_the_tools() {
        let (home, work) = (Path::new("/h/u"), Path::new("/h/u/AnyBot/B"));
        assert_eq!(real_path("~/.ssh/id_rsa", home, work), "/h/u/.ssh/id_rsa");
        assert_eq!(real_path("a/../../../.ssh/k", home, work), "/h/u/.ssh/k");
    }

    // INV-path-4: a rule closes the file however Windows lets it be written, and so does a command that names it
    #[cfg(windows)]
    #[test]
    fn a_rule_closes_a_windows_path_in_every_spelling() {
        use crate::extract::{Where, extract};
        use crate::matcher::{Base, path_matches_case};
        let home = std::env::home_dir().unwrap();
        let (work, own) = (home.join("AnyBot").join("B"), home.join("data"));
        let base = Base {
            home: &home,
            work: &work,
        };
        let full = home.join(".SSH").join("id_rsa").display().to_string();
        let closed = |p: &str| path_matches_case("~/.ssh/**", p, &base, true);
        for raw in [
            full.clone(),
            format!(r"\\?\{full}"),
            r"~\.ssh\id_rsa".to_owned(),
            r"..\..\.ssh.\id_rsa::$DATA".to_owned(),
        ] {
            assert!(closed(&real_path(&raw, &home, &work)), "{raw}");
        }
        let at = Where {
            home: &home,
            work: &work,
            own: &own,
        };
        let args = serde_json::json!({ "command": format!("Get-Content {full}") });
        let named = extract("shell", None, &args, &at).actions;
        assert!(
            named
                .iter()
                .any(|a| a.category == "file" && closed(&a.target))
        );
        assert!(!closed(&real_path(r"C:\x\.ssh\id_rsa", &home, &work)));
    }

    // FR-files-2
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
