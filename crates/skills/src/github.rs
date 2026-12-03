//! Skills from GitHub (a folder, `owner/repo/path`) or from one SKILL.md at an
//! address (FR-skill-5). The folder is listed with one call to the tree API and
//! the files are read from the raw server, a few at a time.

use std::sync::Arc;

use anybot_store::hash_of;
use serde_json::Value;
use tokio::sync::Semaphore;
use tokio::task::JoinSet;

use crate::error::{Error, Result};
use crate::pack::{self, Incoming, MAX_BYTES, MAX_FILES};
use crate::remote::Remote;

/// Files read at the same time.
const PARALLEL: usize = 8;
/// The biggest SKILL.md read from an address.
const MAX_SINGLE: usize = 1024 * 1024;

/// Where a skill is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// A folder in a GitHub repo.
    Dir {
        /// Owner of the repo.
        owner: String,
        /// Repo name.
        repo: String,
        /// Branch, tag or commit; the repo's default one when `None`.
        git_ref: Option<String>,
        /// Folder in the repo, empty for the top.
        path: String,
    },
    /// One SKILL.md at an address.
    File(String),
}

/// What was fetched.
#[derive(Debug, Clone)]
pub struct Fetched {
    /// The files, as they came.
    pub files: Vec<Incoming>,
    /// A fingerprint of the source (GitHub's blob ids), cheap to take again.
    pub hash: String,
}

/// A GitHub folder listing: path in the skill, blob id, size, and whether it is a link.
struct Entry {
    rel: String,
    full: String,
    sha: String,
    size: usize,
    link: bool,
}

fn name_ok(s: &str) -> bool {
    !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

/// What the user typed: a GitHub address, `owner/repo/path`, or the address of a SKILL.md.
pub fn parse(input: &str, raw_base: &str) -> Result<Source> {
    let unknown = || Error::bad("skill_source_unknown", &[]);
    let input = input.trim();
    let from_url = input.starts_with("http://") || input.starts_with("https://");
    let rest = if from_url {
        let url = url::Url::parse(input).map_err(|_| unknown())?;
        match url.host_str() {
            Some("github.com" | "www.github.com") => url.path().trim_matches('/').to_owned(),
            _ if url.path().to_lowercase().ends_with(".md") => {
                return Ok(Source::File(input.to_owned()));
            }
            _ => return Err(unknown()),
        }
    } else {
        input.trim_matches('/').to_owned()
    };
    let parts: Vec<&str> = rest.split('/').filter(|p| !p.is_empty()).collect();
    if parts.len() < 2 || !name_ok(parts[0]) || !name_ok(parts[1]) {
        return Err(unknown());
    }
    let (owner, repo) = (
        parts[0].to_owned(),
        parts[1].trim_end_matches(".git").to_owned(),
    );
    match (from_url, parts.get(2).copied()) {
        (true, Some("blob")) if parts.len() > 4 && parts[parts.len() - 1].ends_with(".md") => {
            Ok(Source::File(format!(
                "{}/{owner}/{repo}/{}/{}",
                raw_base.trim_end_matches('/'),
                parts[3],
                parts[4..].join("/")
            )))
        }
        (true, Some("tree")) if parts.len() > 3 => Ok(Source::Dir {
            owner,
            repo,
            git_ref: Some(parts[3].to_owned()),
            path: parts[4..].join("/"),
        }),
        (true, Some(_)) => Err(unknown()),
        (_, _) => Ok(Source::Dir {
            owner,
            repo,
            git_ref: None,
            path: parts[2..].join("/"),
        }),
    }
}

fn json(body: &[u8]) -> Result<Value> {
    serde_json::from_slice(body)
        .map_err(|_| Error::bad("skill_remote_failed", &[("why", "not JSON")]))
}

/// The files under `path` at `git_ref`, from one tree call (and one more for the default branch).
async fn list(
    remote: &Remote,
    owner: &str,
    repo: &str,
    git_ref: Option<&str>,
    path: &str,
) -> Result<(String, Vec<Entry>)> {
    let api = remote.api.trim_end_matches('/');
    let branch = match git_ref {
        Some(r) => r.to_owned(),
        None => {
            let meta = json(
                &remote
                    .get(&format!("{api}/repos/{owner}/{repo}"), MAX_SINGLE, true)
                    .await?,
            )?;
            meta["default_branch"].as_str().unwrap_or("main").to_owned()
        }
    };
    let url = format!("{api}/repos/{owner}/{repo}/git/trees/{branch}?recursive=1");
    let tree = json(&remote.get(&url, 16 * 1024 * 1024, true).await?)?;
    if tree["truncated"].as_bool() == Some(true) {
        return Err(Error::bad("skill_github_truncated", &[]));
    }
    let prefix = path.trim_matches('/');
    let mut out = Vec::new();
    for e in tree["tree"].as_array().into_iter().flatten() {
        let (Some(full), Some(sha)) = (e["path"].as_str(), e["sha"].as_str()) else {
            continue;
        };
        if e["type"] != "blob" {
            continue;
        }
        let rel = if prefix.is_empty() {
            full
        } else {
            match full.strip_prefix(prefix).and_then(|r| r.strip_prefix('/')) {
                Some(r) => r,
                None => continue,
            }
        };
        out.push(Entry {
            rel: rel.to_owned(),
            full: full.to_owned(),
            sha: sha.to_owned(),
            size: usize::try_from(e["size"].as_u64().unwrap_or(0)).unwrap_or(usize::MAX),
            link: e["mode"] == "120000",
        });
    }
    Ok((branch, out))
}

fn fingerprint(entries: &[Entry]) -> String {
    let mut parts: Vec<String> = entries
        .iter()
        .map(|e| format!("{}={}", e.rel, e.sha))
        .collect();
    parts.sort();
    hash_of(parts.join("\n").as_bytes())
}

/// What the folder looks like now, without reading any file: for 「update available」.
pub async fn dir_hash(remote: &Remote, source: &Source) -> Result<String> {
    let Source::Dir {
        owner,
        repo,
        git_ref,
        path,
    } = source
    else {
        return Err(Error::bad("skill_source_unknown", &[]));
    };
    let wait = remote.limit;
    let job = async {
        let (_, entries) = list(remote, owner, repo, git_ref.as_deref(), path).await?;
        Ok(fingerprint(&entries))
    };
    tokio::time::timeout(wait, job)
        .await
        .map_err(|_| Error::bad("skill_remote_slow", &[]))?
}

async fn read_files(
    remote: &Remote,
    owner: &str,
    repo: &str,
    branch: &str,
    entries: Vec<Entry>,
) -> Result<Vec<Incoming>> {
    let raw = remote.raw.trim_end_matches('/').to_owned();
    let gate = Arc::new(Semaphore::new(PARALLEL));
    let mut jobs = JoinSet::new();
    for (i, e) in entries.into_iter().enumerate() {
        if e.link {
            jobs.spawn(async move {
                (
                    i,
                    Ok(Incoming {
                        path: e.rel,
                        content: Vec::new(),
                        symlink: true,
                    }),
                )
            });
            continue;
        }
        let (remote, gate) = (remote.clone(), gate.clone());
        let url = format!(
            "{raw}/{owner}/{repo}/{branch}/{}",
            e.full.split('/').map(encode).collect::<Vec<_>>().join("/")
        );
        jobs.spawn(async move {
            let _slot = gate.acquire().await;
            let body = remote.get(&url, MAX_BYTES, false).await;
            (i, body.map(|content| Incoming::new(e.rel, content)))
        });
    }
    let mut done: Vec<(usize, Incoming)> = Vec::new();
    while let Some(r) = jobs.join_next().await {
        let (i, file) =
            r.map_err(|e| Error::bad("skill_remote_failed", &[("why", &e.to_string())]))?;
        done.push((i, file?));
    }
    done.sort_by_key(|(i, _)| *i);
    Ok(done.into_iter().map(|(_, f)| f).collect())
}

fn encode(segment: &str) -> String {
    segment
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

async fn fetch_dir(
    remote: &Remote,
    owner: &str,
    repo: &str,
    git_ref: Option<&str>,
    path: &str,
) -> Result<Fetched> {
    let (branch, entries) = list(remote, owner, repo, git_ref, path).await?;
    let bytes: usize = entries.iter().map(|e| e.size).sum();
    if entries.len() > MAX_FILES || bytes > MAX_BYTES {
        return Err(pack::too_big(entries.len(), bytes));
    }
    if !entries.iter().any(|e| e.rel == "SKILL.md") {
        return Err(Error::bad("skill_no_md", &[]));
    }
    let hash = fingerprint(&entries);
    let files = read_files(remote, owner, repo, &branch, entries).await?;
    Ok(Fetched { files, hash })
}

/// Read the skill at `source`. Nothing is kept; the caller checks and stages it.
pub async fn fetch(remote: &Remote, source: &Source) -> Result<Fetched> {
    let job = async {
        match source {
            Source::Dir {
                owner,
                repo,
                git_ref,
                path,
            } => fetch_dir(remote, owner, repo, git_ref.as_deref(), path).await,
            Source::File(url) => {
                let body = remote.get(url, MAX_SINGLE, false).await?;
                let hash = hash_of(&body);
                Ok(Fetched {
                    files: vec![Incoming::new("SKILL.md", body)],
                    hash,
                })
            }
        }
    };
    tokio::time::timeout(remote.limit, job)
        .await
        .map_err(|_| Error::bad("skill_remote_slow", &[]))?
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;
    use std::time::Instant;

    use super::*;
    use crate::fake::FakeGithub;

    const RAW: &str = "https://raw.githubusercontent.com";
    const MD: &str = "---\nname: xlsx\ndescription: d\n---\nbody";

    fn dir(path: &str) -> Source {
        Source::Dir {
            owner: "o".into(),
            repo: "r".into(),
            git_ref: None,
            path: path.into(),
        }
    }

    fn code_of(e: &Error) -> String {
        anybot_core::flat(&e.to_string())
    }

    // FR-skill-5
    #[test]
    fn the_ways_to_say_where_a_skill_is() {
        assert_eq!(parse("o/r/skills/xlsx", RAW).unwrap(), dir("skills/xlsx"));
        assert_eq!(parse("o/r", RAW).unwrap(), dir(""));
        let tree = parse("https://github.com/o/r/tree/dev/skills/xlsx", RAW).unwrap();
        assert_eq!(
            tree,
            Source::Dir {
                owner: "o".into(),
                repo: "r".into(),
                git_ref: Some("dev".into()),
                path: "skills/xlsx".into()
            }
        );
        let blob = parse("https://github.com/o/r/blob/main/x/SKILL.md", RAW).unwrap();
        assert_eq!(blob, Source::File(format!("{RAW}/o/r/main/x/SKILL.md")));
        let any = parse("https://example.com/a/SKILL.md", RAW).unwrap();
        assert_eq!(any, Source::File("https://example.com/a/SKILL.md".into()));
        for bad in [
            "",
            "nothing",
            "https://example.com/page",
            "https://github.com/o",
        ] {
            assert!(parse(bad, RAW).is_err(), "{bad}");
        }
    }

    // FR-skill-5
    #[tokio::test]
    async fn a_folder_is_listed_once_and_its_files_read() {
        let fake = FakeGithub::with_skill(
            "xlsx",
            &[
                ("SKILL.md", MD),
                ("scripts/run.py", "print(1)"),
                ("references/a b.md", "ref"),
            ],
        )
        .await
        .unwrap();
        fake.put("skills/other/SKILL.md", "not this one");
        let remote = Remote::fake(&fake.base);
        let got = fetch(&remote, &dir("skills/xlsx")).await.unwrap();
        let mut paths: Vec<_> = got.files.iter().map(|f| f.path.as_str()).collect();
        paths.sort_unstable();
        assert_eq!(paths, ["SKILL.md", "references/a b.md", "scripts/run.py"]);
        assert_eq!(
            got.hash,
            dir_hash(&remote, &dir("skills/xlsx")).await.unwrap()
        );
        fake.put("skills/xlsx/SKILL.md", "changed");
        assert_ne!(
            got.hash,
            dir_hash(&remote, &dir("skills/xlsx")).await.unwrap()
        );
    }

    // NFR-skill-2
    #[tokio::test]
    async fn a_hundred_files_come_well_inside_twenty_seconds() {
        let mut files: Vec<(String, String)> = vec![("SKILL.md".into(), MD.into())];
        files.extend((0..99).map(|i| (format!("references/{i}.md"), format!("file {i}"))));
        let refs: Vec<(&str, &str)> = files
            .iter()
            .map(|(a, b)| (a.as_str(), b.as_str()))
            .collect();
        let fake = FakeGithub::with_skill("big", &refs).await.unwrap();
        let start = Instant::now();
        let got = fetch(&Remote::fake(&fake.base), &dir("skills/big"))
            .await
            .unwrap();
        assert_eq!(got.files.len(), 100);
        assert!(start.elapsed().as_secs() < 20);
    }

    // NFR-skill-2
    #[tokio::test]
    async fn a_rate_limit_says_so_and_a_slow_source_gives_up() {
        let fake = FakeGithub::with_skill("xlsx", &[("SKILL.md", MD)])
            .await
            .unwrap();
        *fake.limited.lock().unwrap() = true;
        let e = fetch(&Remote::fake(&fake.base), &dir("skills/xlsx"))
            .await
            .unwrap_err();
        assert_eq!(code_of(&e), "skill_github_limited");
        *fake.limited.lock().unwrap() = false;
        let mut remote = Remote::fake(&fake.base);
        remote.limit = std::time::Duration::ZERO;
        let e = fetch(&remote, &dir("skills/xlsx")).await.unwrap_err();
        assert_eq!(code_of(&e), "skill_remote_slow");
    }

    // FR-skill-3
    #[tokio::test]
    async fn too_many_files_is_refused_before_any_is_read() {
        let mut files: Vec<(String, String)> = vec![("SKILL.md".into(), MD.into())];
        files.extend((0..100).map(|i| (format!("references/{i}.md"), "x".to_owned())));
        let refs: Vec<(&str, &str)> = files
            .iter()
            .map(|(a, b)| (a.as_str(), b.as_str()))
            .collect();
        let fake = FakeGithub::with_skill("big", &refs).await.unwrap();
        let e = fetch(&Remote::fake(&fake.base), &dir("skills/big"))
            .await
            .unwrap_err();
        assert!(code_of(&e).starts_with("skill_too_big(files=101"), "{e}");
        assert_eq!(
            fake.requests.load(Ordering::Relaxed),
            2,
            "only the two listing calls"
        );
    }

    #[tokio::test]
    async fn a_folder_without_skill_md_and_a_missing_one_are_said_so() {
        let fake = FakeGithub::with_skill("x", &[("README.md", "hi")])
            .await
            .unwrap();
        let remote = Remote::fake(&fake.base);
        let e = fetch(&remote, &dir("skills/x")).await.unwrap_err();
        assert_eq!(code_of(&e), "skill_no_md");
        let e = fetch(&remote, &dir("skills/none")).await.unwrap_err();
        assert_eq!(code_of(&e), "skill_no_md");
    }

    // NFR-skill-4
    #[tokio::test]
    async fn a_symbolic_link_in_the_folder_is_passed_on_so_it_is_refused() {
        let fake = FakeGithub::with_skill("x", &[("SKILL.md", MD), ("scripts/l", "../../etc")])
            .await
            .unwrap();
        fake.repo
            .lock()
            .unwrap()
            .links
            .push("skills/x/scripts/l".into());
        let got = fetch(&Remote::fake(&fake.base), &dir("skills/x"))
            .await
            .unwrap();
        let link = got.files.iter().find(|f| f.path == "scripts/l").unwrap();
        assert!(link.symlink);
        assert!(pack::pack(got.files).is_err());
    }

    // FR-skill-5
    #[tokio::test]
    async fn one_skill_md_at_an_address_is_one_file() {
        let fake = FakeGithub::with_skill("xlsx", &[("SKILL.md", MD)])
            .await
            .unwrap();
        let url = format!("{}/o/r/main/skills/xlsx/SKILL.md", fake.base);
        let got = fetch(&Remote::fake(&fake.base), &Source::File(url))
            .await
            .unwrap();
        assert_eq!(got.files.len(), 1);
        assert_eq!(got.files[0].path, "SKILL.md");
        assert_eq!(got.files[0].content, MD.as_bytes());
    }
}
