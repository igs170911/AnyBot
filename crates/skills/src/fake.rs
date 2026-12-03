//! A fake GitHub on this machine for tests (NFR-skill-2): serves the tree
//! API and raw files from a table, can answer 「rate limited」, and counts requests.
//! Tests never reach the real GitHub.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

/// What the fake serves.
#[derive(Debug, Default)]
pub struct Repo {
    /// Files by path in the repo.
    pub files: BTreeMap<String, Vec<u8>>,
    /// Paths that are symbolic links.
    pub links: Vec<String>,
}

/// A running fake.
pub struct FakeGithub {
    /// `http://127.0.0.1:port`
    pub base: String,
    /// The repo `o/r` it serves, replaceable while it runs.
    pub repo: Arc<Mutex<Repo>>,
    /// Answer every request with 「rate limited」.
    pub limited: Arc<Mutex<bool>>,
    /// Requests so far.
    pub requests: Arc<AtomicUsize>,
}

fn sha_of(bytes: &[u8]) -> String {
    anybot_store::hash_of(bytes)
}

/// `%20` and the like turned back into bytes.
fn unescape(path: &str) -> String {
    let bytes = path.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let hex = bytes
            .get(i + 1..i + 3)
            .and_then(|h| std::str::from_utf8(h).ok());
        match (bytes[i], hex.and_then(|h| u8::from_str_radix(h, 16).ok())) {
            (b'%', Some(b)) => {
                out.push(b);
                i += 3;
            }
            (b, _) => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn answer(path: &str, repo: &Repo) -> (u16, Vec<u8>) {
    let path = unescape(path.split('?').next().unwrap_or(""));
    let path = path.as_str();
    if path == "/repos/o/r" {
        return (
            200,
            json!({ "default_branch": "main" }).to_string().into_bytes(),
        );
    }
    if path == "/repos/o/r/git/trees/main" {
        let tree: Vec<_> = repo
            .files
            .iter()
            .map(|(p, c)| {
                let mode = if repo.links.contains(p) { "120000" } else { "100644" };
                json!({ "path": p, "type": "blob", "mode": mode, "sha": sha_of(c), "size": c.len() })
            })
            .collect();
        return (
            200,
            json!({ "tree": tree, "truncated": false })
                .to_string()
                .into_bytes(),
        );
    }
    match path.strip_prefix("/o/r/main/") {
        Some(rel) => match repo.files.get(rel) {
            Some(c) => (200, c.clone()),
            None => (404, b"missing".to_vec()),
        },
        None => (404, b"missing".to_vec()),
    }
}

impl FakeGithub {
    /// Start serving on a free port.
    pub async fn start(repo: Repo) -> std::io::Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let base = format!("http://{}", listener.local_addr()?);
        let repo = Arc::new(Mutex::new(repo));
        let limited = Arc::new(Mutex::new(false));
        let requests = Arc::new(AtomicUsize::new(0));
        let (r, l, n) = (repo.clone(), limited.clone(), requests.clone());
        tokio::spawn(async move {
            while let Ok((mut sock, _)) = listener.accept().await {
                let (r, l, n) = (r.clone(), l.clone(), n.clone());
                tokio::spawn(async move {
                    let mut buf = vec![0u8; 8192];
                    let Ok(len) = sock.read(&mut buf).await else {
                        return;
                    };
                    let head = String::from_utf8_lossy(&buf[..len]).into_owned();
                    let path = head.split_whitespace().nth(1).unwrap_or("/").to_owned();
                    n.fetch_add(1, Ordering::Relaxed);
                    let limited = l.lock().map(|g| *g).unwrap_or(false);
                    let (status, body, extra) = if limited {
                        (403, b"rate limit".to_vec(), "x-ratelimit-remaining: 0\r\n")
                    } else {
                        let repo = r
                            .lock()
                            .map(|g| answer(&path, &g))
                            .unwrap_or((500, Vec::new()));
                        (repo.0, repo.1, "")
                    };
                    let head = format!(
                        "HTTP/1.1 {status} X\r\ncontent-length: {}\r\n{extra}connection: close\r\n\r\n",
                        body.len()
                    );
                    let _ = sock.write_all(head.as_bytes()).await;
                    let _ = sock.write_all(&body).await;
                    let _ = sock.shutdown().await;
                });
            }
        });
        Ok(Self {
            base,
            repo,
            limited,
            requests,
        })
    }

    /// A fake serving one skill folder `skills/<name>` with the given files.
    pub async fn with_skill(name: &str, files: &[(&str, &str)]) -> std::io::Result<Self> {
        let mut repo = Repo::default();
        for (p, c) in files {
            repo.files
                .insert(format!("skills/{name}/{p}"), c.as_bytes().to_vec());
        }
        Self::start(repo).await
    }

    /// Change one file (or add it).
    pub fn put(&self, path: &str, content: &str) {
        if let Ok(mut r) = self.repo.lock() {
            r.files.insert(path.to_owned(), content.as_bytes().to_vec());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escaped_bytes_are_turned_back() {
        assert_eq!(unescape("/a%20b/%E4%B8%AD.md"), "/a b/中.md");
        assert_eq!(unescape("/100%"), "/100%");
    }

    #[test]
    fn the_tree_and_the_files_are_answered() {
        let mut repo = Repo::default();
        repo.files
            .insert("skills/x/SKILL.md".into(), b"hi".to_vec());
        let (status, body) = answer("/repos/o/r/git/trees/main?recursive=1", &repo);
        assert_eq!(status, 200);
        assert!(String::from_utf8_lossy(&body).contains("skills/x/SKILL.md"));
        assert_eq!(
            answer("/o/r/main/skills/x/SKILL.md", &repo),
            (200, b"hi".to_vec())
        );
        assert_eq!(answer("/o/r/main/none", &repo).0, 404);
    }
}
