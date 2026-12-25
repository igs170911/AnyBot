//! 「開專案」 with an address: get a project from GitHub.

use std::path::{Path, PathBuf};

use super::RepoError;
use super::run::git;

/// A repository on GitHub, as an address named it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    /// Where git gets it from.
    pub url: String,
    /// `owner/name`.
    pub slug: String,
}

/// One part of `owner/name`: what GitHub allows, and nothing that is a path or an option.
fn plain(part: &str) -> bool {
    let ok = |c: char| c.is_ascii_alphanumeric() || "-_.".contains(c);
    !part.is_empty() && !part.starts_with(['.', '-']) && part.chars().all(ok)
}

impl Source {
    /// Read an address a person pasted (also of a page inside the repository); `None` when it is not one of GitHub.
    pub fn read(raw: &str) -> Option<Self> {
        let raw = raw.trim();
        // a sign-in kept in the address (`https://token@github.com/…`) is left out
        let bare = raw.strip_prefix("https://").and_then(|r| {
            let (who, rest) = r.split_once('@')?;
            (!who.contains('/')).then(|| format!("https://{rest}"))
        });
        let raw = bare.as_deref().unwrap_or(raw);
        let ssh = raw
            .strip_prefix("git@github.com:")
            .or_else(|| raw.strip_prefix("ssh://git@github.com/"));
        let web = ["https://github.com/", "http://github.com/", "github.com/"]
            .iter()
            .find_map(|p| raw.strip_prefix(p));
        let rest = ssh.or(web)?;
        let rest = rest.split(['?', '#']).next()?;
        let mut parts = rest.split('/');
        let (owner, name) = (parts.next()?, parts.next()?);
        let name = name.strip_suffix(".git").unwrap_or(name);
        if !plain(owner) || !plain(name) {
            return None;
        }
        let slug = format!("{owner}/{name}");
        let url = match ssh {
            Some(_) => format!("git@github.com:{slug}.git"),
            None => format!("https://github.com/{slug}.git"),
        };
        Some(Self { url, slug })
    }
}

/// Get it into a folder of its own below `base`. One that is there already is used as it is.
pub async fn clone(from: &Source, base: &Path) -> Result<PathBuf, RepoError> {
    std::fs::create_dir_all(base).map_err(RepoError::io)?;
    let name = from.slug.split('/').next_back().unwrap_or("project");
    for dir in [base.join(name), base.join(from.slug.replace('/', "-"))] {
        if dir.exists() {
            let url = git(&dir, &["config", "--get", "remote.origin.url"], &[]).await;
            let same = url.is_ok_and(|u| {
                u.trim() == from.url || Source::read(&u).is_some_and(|s| s.slug == from.slug)
            });
            if same {
                return Ok(dir);
            }
            continue;
        }
        // beside its place until it is whole: half a project must not be taken for one
        let part = base.join(format!(".{name}.part"));
        if part.exists() {
            std::fs::remove_dir_all(&part).map_err(RepoError::io)?;
        }
        let at = part.to_string_lossy();
        git(base, &["clone", "--quiet", "--", &from.url, &at], &[]).await?;
        std::fs::rename(&part, &dir).map_err(RepoError::io)?;
        return Ok(dir);
    }
    Err(RepoError::Failed(base.join(name).display().to_string()))
}

#[cfg(test)]
mod tests {
    use super::super::tests::{place, put, sh};
    use super::*;

    #[test]
    fn addresses_of_github_are_read_and_others_are_not() {
        let https = "https://github.com/me/app.git";
        for raw in [
            "https://github.com/me/app",
            " https://github.com/me/app.git ",
            "github.com/me/app/",
            "https://me:secret@github.com/me/app.git",
            "https://github.com/me/app/pull/3?x=1#y",
        ] {
            assert_eq!(Source::read(raw).unwrap().url, https, "{raw}");
        }
        let ssh = Source::read("git@github.com:me/app.git").unwrap();
        assert_eq!(ssh.url, "git@github.com:me/app.git");
        for raw in [
            "",
            "/code/app",
            "https://github.com/me",
            "https://github.com.evil.example/me/app",
            "https://github.com@evil.example/me/app",
            "https://example.com/me/app",
            "https://github.com/me/..",
            "https://github.com/-u/app",
            "ext::sh -c x",
        ] {
            assert_eq!(Source::read(raw), None, "{raw}");
        }
    }

    #[tokio::test]
    async fn a_project_is_got_once_and_another_of_the_same_name_beside_it() {
        let (base, app) = place("clone");
        let from = |slug: &str| Source {
            url: app.display().to_string(),
            slug: slug.into(),
        };
        let into = base.join("projects");
        let dir = clone(&from("me/app"), &into).await.unwrap();
        assert_eq!(dir, into.join("app"));
        assert!(dir.join("web/b.txt").is_file());
        put(&dir, "a.txt", "work\n");
        assert_eq!(clone(&from("me/app"), &into).await.unwrap(), dir);
        assert_eq!(
            std::fs::read_to_string(dir.join("a.txt")).unwrap(),
            "work\n"
        );
        sh(
            &dir,
            &["config", "remote.origin.url", "https://github.com/you/app"],
        );
        assert_eq!(
            clone(&from("me/app"), &into).await.unwrap(),
            into.join("me-app")
        );
        let bad = Source {
            url: base.join("nothing").display().to_string(),
            slug: "me/bad".into(),
        };
        assert!(matches!(
            clone(&bad, &into).await,
            Err(RepoError::Failed(_))
        ));
        assert!(!into.join("bad").exists());
    }
}
