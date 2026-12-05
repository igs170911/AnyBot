//! A local fake release server (not a real external service) and signing
//! with the public test key, for the tests of this crate and the ones built on it.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

use crate::keys::{TEST_SEED, pkcs8_of_seed};
use crate::{FileEntry, PublicKey, Release, release_text, sign};

/// The public test key.
pub fn test_key() -> PublicKey {
    crate::keys::test_key()
}

/// The test key in the form [`sign`] takes.
pub fn test_pkcs8() -> Vec<u8> {
    pkcs8_of_seed(&TEST_SEED)
}

/// Lower-case hex SHA-256 of `bytes`.
pub fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    crate::release::hex(&Sha256::digest(bytes))
}

/// A web server on 127.0.0.1 answering `GET <path>` with the bytes put there.
#[derive(Debug, Clone)]
pub struct FakeServer {
    /// `http://127.0.0.1:<port>`.
    pub base: String,
    files: Arc<Mutex<HashMap<String, Vec<u8>>>>,
    hits: Arc<Mutex<Vec<String>>>,
}

impl FakeServer {
    /// Start one.
    pub async fn start() -> std::io::Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let port = listener.local_addr()?.port();
        let files: Arc<Mutex<HashMap<String, Vec<u8>>>> = Arc::default();
        let hits: Arc<Mutex<Vec<String>>> = Arc::default();
        let (f, h) = (files.clone(), hits.clone());
        tokio::spawn(async move {
            while let Ok((mut s, _)) = listener.accept().await {
                let (f, h) = (f.clone(), h.clone());
                tokio::spawn(async move {
                    let mut buf = vec![0u8; 8192];
                    let n = s.read(&mut buf).await.unwrap_or(0);
                    let head = String::from_utf8_lossy(&buf[..n]).to_string();
                    let path = head.split_whitespace().nth(1).unwrap_or("/").to_owned();
                    h.lock().map(|mut v| v.push(path.clone())).ok();
                    let body = f.lock().ok().and_then(|m| m.get(&path).cloned());
                    let (status, body) = match body {
                        Some(b) => ("200 OK", b),
                        None => ("404 Not Found", b"missing".to_vec()),
                    };
                    let head = format!(
                        "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    );
                    let _ = s.write_all(head.as_bytes()).await;
                    let _ = s.write_all(&body).await;
                    let _ = s.shutdown().await;
                });
            }
        });
        Ok(Self {
            base: format!("http://127.0.0.1:{port}"),
            files,
            hits,
        })
    }

    /// Serve `bytes` at `path`.
    pub fn put(&self, path: &str, bytes: impl Into<Vec<u8>>) {
        if let Ok(mut m) = self.files.lock() {
            m.insert(path.to_owned(), bytes.into());
        }
    }

    /// The paths asked for so far.
    pub fn hits(&self) -> Vec<String> {
        self.hits.lock().map(|v| v.clone()).unwrap_or_default()
    }

    /// Publish release `version` with one program per `(os, arch, bytes)`,
    /// signed with the test key, at `/latest.json` and `/latest.json.sig`.
    pub fn publish(&self, version: &str, programs: &[(&str, &str, &[u8])]) -> Release {
        let files = programs
            .iter()
            .map(|(os, arch, bytes)| {
                let path = format!("/{version}/anybot-{os}-{arch}");
                self.put(&path, bytes.to_vec());
                FileEntry {
                    os: (*os).to_owned(),
                    arch: (*arch).to_owned(),
                    url: format!("{}{path}", self.base),
                    sha256: sha256_hex(bytes),
                    size: bytes.len() as u64,
                }
            })
            .collect();
        let release = Release {
            version: version.to_owned(),
            date: "2026-12-20".to_owned(),
            notes: [
                ("zh-TW".to_owned(), "- test release".to_owned()),
                ("en".to_owned(), "- test release".to_owned()),
            ]
            .into(),
            files,
        };
        let text = release_text(&release);
        let sig = sign(&test_pkcs8(), &text).unwrap_or_default();
        self.put("/latest.json", text);
        self.put("/latest.json.sig", sig);
        release
    }
}
