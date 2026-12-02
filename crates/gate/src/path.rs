//! Paths for the rules: the model's path made real with the resolver the
//! file tools use ([`anybot_tools::paths`]), and a rule's pattern with `~` and
//! `{workdir}` filled in.

use std::path::Path;

/// The real, absolute path of `raw`, as text.
pub(super) fn real_path(raw: &str, home: &Path, work: &Path) -> String {
    anybot_tools::paths::real_path(raw, home, work)
        .to_string_lossy()
        .into_owned()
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

    // FR-gate-10, FR-files-20
    #[test]
    fn the_gate_resolves_like_the_tools() {
        let (home, work) = (Path::new("/h/u"), Path::new("/h/u/AnyBot/B"));
        assert_eq!(real_path("~/.ssh/id_rsa", home, work), "/h/u/.ssh/id_rsa");
        assert_eq!(real_path("a/../../../.ssh/k", home, work), "/h/u/.ssh/k");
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
