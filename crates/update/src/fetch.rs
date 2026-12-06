//! Getting the release list and a program from the update source, checked while it comes in.

use std::path::{Path, PathBuf};
use std::time::Duration;

use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use crate::release::hex;
use crate::{Error, FileEntry, PublicKey, Release, Result, Signed};

/// The largest release list or signature taken.
const LIST_MAX: usize = 1024 * 1024;
/// The largest program taken, whatever the list says.
pub(crate) const FILE_MAX: u64 = 300 * 1024 * 1024;

fn client() -> Result<reqwest::Client> {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .read_timeout(Duration::from_secs(60))
        .build()
        .map_err(|e| Error::Download(e.to_string()))
}

fn failed(e: impl std::fmt::Display) -> Error {
    Error::Download(e.to_string())
}

async fn get(url: &str) -> Result<reqwest::Response> {
    let resp = client()?.get(url).send().await.map_err(failed)?;
    if !resp.status().is_success() {
        return Err(Error::Download(format!("HTTP {}", resp.status().as_u16())));
    }
    Ok(resp)
}

async fn get_small(url: &str) -> Result<String> {
    let mut resp = get(url).await?;
    let mut out = Vec::new();
    while let Some(chunk) = resp.chunk().await.map_err(failed)? {
        out.extend_from_slice(&chunk);
        if out.len() > LIST_MAX {
            return Err(Error::TooBig);
        }
    }
    String::from_utf8(out).map_err(|e| Error::BadList(e.to_string()))
}

/// Get `latest.json` and its signature from `source` and open it with `keys`.
pub async fn fetch_release(source: &str, keys: &[PublicKey]) -> Result<(Signed, Release)> {
    let base = source.trim().trim_end_matches('/');
    if base.is_empty() {
        return Err(Error::NoSource);
    }
    let text = get_small(&format!("{base}/latest.json")).await?;
    let sig = get_small(&format!("{base}/latest.json.sig")).await?;
    let signed = Signed {
        text,
        sig: sig.trim().to_owned(),
    };
    let release = signed.open(keys)?;
    Ok((signed, release))
}

/// A program coming in: counted and hashed piece by piece, put under its name
/// only when it is complete and its checksum is the one in the list. A stage
/// dropped before [`Stage::finish`] leaves nothing behind.
#[derive(Debug)]
pub struct Stage {
    part: PathBuf,
    path: PathBuf,
    entry: FileEntry,
    file: Option<tokio::fs::File>,
    hash: Sha256,
    size: u64,
}

impl Stage {
    /// Start receiving `entry` into `dir/name`.
    pub async fn new(dir: &Path, name: &str, entry: &FileEntry) -> Result<Self> {
        if entry.size > FILE_MAX {
            return Err(Error::TooBig);
        }
        tokio::fs::create_dir_all(dir).await.map_err(failed)?;
        let part = dir.join(format!(".{name}.part"));
        let file = tokio::fs::File::create(&part).await.map_err(failed)?;
        Ok(Self {
            part,
            path: dir.join(name),
            entry: entry.clone(),
            file: Some(file),
            hash: Sha256::new(),
            size: 0,
        })
    }

    /// The next piece.
    pub async fn add(&mut self, chunk: &[u8]) -> Result<()> {
        self.size += chunk.len() as u64;
        if self.size > self.entry.size {
            return Err(Error::TooBig);
        }
        self.hash.update(chunk);
        match self.file.as_mut() {
            Some(f) => f.write_all(chunk).await.map_err(failed),
            None => Err(Error::Download("closed".into())),
        }
    }

    /// Check the whole file and give it its name; the path of the program.
    pub async fn finish(mut self) -> Result<PathBuf> {
        let Some(mut file) = self.file.take() else {
            return Err(Error::Download("closed".into()));
        };
        file.flush().await.map_err(failed)?;
        file.sync_all().await.map_err(failed)?;
        drop(file);
        let sum = hex(&std::mem::take(&mut self.hash).finalize());
        if self.size != self.entry.size || !sum.eq_ignore_ascii_case(&self.entry.sha256) {
            return Err(Error::BadChecksum);
        }
        crate::swap::make_runnable(&self.part).map_err(failed)?;
        tokio::fs::rename(&self.part, &self.path)
            .await
            .map_err(failed)?;
        Ok(self.path.clone())
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.part);
    }
}

/// Lower-case hex SHA-256 of the file at `path`, read piece by piece.
pub(crate) async fn sha_of_file(path: &Path) -> Option<String> {
    let mut f = tokio::fs::File::open(path).await.ok()?;
    let mut hash = Sha256::new();
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        let n = f.read(&mut buf).await.ok()?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
    }
    Some(hex(&hash.finalize()))
}

/// The program of `entry` in `dir`: the one already there when its checksum
/// matches, otherwise downloaded now and checked.
pub async fn fetch_file(entry: &FileEntry, dir: &Path) -> Result<PathBuf> {
    let name = format!("anybot-{}-{}", entry.os, entry.arch);
    fetch_to(entry, dir, &name, &|_| {}).await
}

/// The file of `entry` as `dir/name`: the one already there when its checksum
/// matches, otherwise downloaded now and checked (a model, a library…: one way
/// to fetch and check for everything AnyBot downloads). `seen` is told the
/// bytes received so far.
pub async fn fetch_to(
    entry: &FileEntry,
    dir: &Path,
    name: &str,
    seen: &(dyn Fn(u64) + Sync),
) -> Result<PathBuf> {
    let path = dir.join(name);
    if sha_of_file(&path)
        .await
        .is_some_and(|s| s.eq_ignore_ascii_case(&entry.sha256))
    {
        return Ok(path);
    }
    let mut stage = Stage::new(dir, name, entry).await?;
    let mut resp = get(&entry.url).await?;
    let mut got = 0u64;
    while let Some(chunk) = resp.chunk().await.map_err(failed)? {
        stage.add(&chunk).await?;
        got += chunk.len() as u64;
        seen(got);
    }
    stage.finish().await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{FakeServer, test_key};

    fn dir(name: &str) -> PathBuf {
        anybot_store::scratch::dir("update-tests", name)
    }

    // FR-set-26
    #[tokio::test]
    async fn the_list_comes_from_the_source_and_the_program_is_checked_and_kept() {
        let srv = FakeServer::start().await.unwrap();
        srv.publish("0.2.0", &[("linux", "x86_64", b"new program")]);
        let (signed, release) = fetch_release(&format!("{}/", srv.base), &[test_key()])
            .await
            .unwrap();
        assert_eq!(release.version, "0.2.0");
        assert!(signed.text.contains("0.2.0"));
        let d = dir("fetch");
        let entry = release.file_for("linux", "x86_64").unwrap();
        let path = fetch_file(entry, &d).await.unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"new program");
        // the second time it is already there: no download
        let before = srv.hits().len();
        assert_eq!(fetch_file(entry, &d).await.unwrap(), path);
        assert_eq!(srv.hits().len(), before);
    }

    // NFR-sys-17
    #[tokio::test]
    async fn no_source_means_no_connection() {
        assert_eq!(
            fetch_release("  ", &[test_key()]).await,
            Err(Error::NoSource)
        );
    }

    // FR-set-26
    #[tokio::test]
    async fn a_list_signed_by_someone_else_or_missing_is_refused() {
        let srv = FakeServer::start().await.unwrap();
        let r = fetch_release(&srv.base, &[test_key()]).await;
        assert_eq!(r, Err(Error::Download("HTTP 404".into())));
        srv.publish("0.2.0", &[("linux", "x86_64", b"x")]);
        let r = fetch_release(&srv.base, &[PublicKey([1; 32])]).await;
        assert_eq!(r, Err(Error::BadSignature));
        srv.put("/latest.json", vec![b'x'; LIST_MAX + 10]);
        assert_eq!(
            fetch_release(&srv.base, &[test_key()]).await,
            Err(Error::TooBig)
        );
    }

    // FR-set-26
    #[tokio::test]
    async fn a_changed_or_longer_program_is_refused_and_nothing_is_left() {
        let srv = FakeServer::start().await.unwrap();
        let release = srv.publish("0.2.0", &[("linux", "x86_64", b"good")]);
        let entry = release.file_for("linux", "x86_64").unwrap();
        let d = dir("bad");
        srv.put("/0.2.0/anybot-linux-x86_64", b"evil".to_vec());
        assert_eq!(fetch_file(entry, &d).await, Err(Error::BadChecksum));
        srv.put("/0.2.0/anybot-linux-x86_64", b"good and more".to_vec());
        assert_eq!(fetch_file(entry, &d).await, Err(Error::TooBig));
        let left: Vec<_> = std::fs::read_dir(&d).unwrap().collect();
        assert!(left.is_empty(), "{left:?}");
        let mut huge = entry.clone();
        huge.size = FILE_MAX + 1;
        assert_eq!(Stage::new(&d, "x", &huge).await.err(), Some(Error::TooBig));
    }

    // FR-mem-10
    #[tokio::test]
    async fn any_file_is_fetched_under_its_name_and_counted() {
        let srv = FakeServer::start().await.unwrap();
        srv.put("/m/model.onnx", b"weights".to_vec());
        let entry = FileEntry {
            os: String::new(),
            arch: String::new(),
            url: format!("{}/m/model.onnx", srv.base),
            sha256: crate::test_support::sha256_hex(b"weights"),
            size: 7,
        };
        let d = dir("any");
        let seen = std::sync::Mutex::new(0u64);
        let path = fetch_to(&entry, &d, "model.onnx", &|n| *seen.lock().unwrap() = n)
            .await
            .unwrap();
        assert_eq!(path, d.join("model.onnx"));
        assert_eq!(std::fs::read(&path).unwrap(), b"weights");
        assert_eq!(*seen.lock().unwrap(), 7);
    }
}
