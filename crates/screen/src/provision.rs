//! Getting the driver the screen tool runs on (FR-scr-21, FR-scr-22): AnyBot
//! brings it. One pinned version with its checksum is listed here; the copy
//! shipped next to the program is used when it is there, otherwise the file
//! is downloaded once into `<data folder>/tools/` and its checksum compared.
//! Nothing is installed in the system, nothing needs `sudo`, no PATH changes.

use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;

use crate::backend::NotReady;

/// The largest driver file taken, in bytes.
const MAX_BYTES: u64 = 300 * 1024 * 1024;

/// One driver file for one platform.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub os: String,
    pub arch: String,
    /// The file's name, in the shipped folder and under `tools/<version>/`.
    pub file: String,
    pub url: String,
    /// Lower-case hex of the file's SHA-256.
    pub sha256: String,
}

/// The only driver version this AnyBot knows (FR-scr-22): it changes when AnyBot does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    pub version: String,
    pub entries: Vec<Entry>,
}

/// The list this build ships with. It stays empty until the trial (#65) has
/// chosen the driver and its files: until then no platform has one.
pub fn pinned() -> Manifest {
    Manifest {
        version: "none".to_owned(),
        entries: Vec::new(),
    }
}

/// Finds, checks or fetches the driver file of this platform.
#[derive(Debug, Clone)]
pub struct Provision {
    tools: PathBuf,
    shipped: Option<PathBuf>,
    manifest: Manifest,
    os: String,
    arch: String,
}

fn sha_of(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

/// Whether `path` is a file whose checksum is `want`.
async fn is_good(path: &Path, want: &str) -> bool {
    tokio::fs::read(path)
        .await
        .is_ok_and(|b| sha_of(&b).eq_ignore_ascii_case(want))
}

fn failed(why: impl std::fmt::Display) -> NotReady {
    NotReady::with(
        "download_failed",
        serde_json::json!({ "why": why.to_string() }),
    )
}

impl Provision {
    /// `tools` is `<data folder>/tools`; `shipped` the folder next to the program that may hold the files.
    pub fn new(tools: PathBuf, shipped: Option<PathBuf>, manifest: Manifest) -> Self {
        Self {
            tools,
            shipped,
            manifest,
            os: std::env::consts::OS.to_owned(),
            arch: std::env::consts::ARCH.to_owned(),
        }
    }

    /// Pretend to be another platform (for tests).
    #[must_use]
    pub fn on(mut self, os: &str, arch: &str) -> Self {
        self.os = os.to_owned();
        self.arch = arch.to_owned();
        self
    }

    /// The path of the driver, shipped, already downloaded, or downloaded now.
    pub async fn ensure(&self) -> Result<PathBuf, NotReady> {
        let entry = self
            .manifest
            .entries
            .iter()
            .find(|e| e.os == self.os && e.arch == self.arch)
            .ok_or_else(|| NotReady::new("no_driver"))?;
        if let Some(dir) = &self.shipped {
            let path = dir.join(&entry.file);
            if is_good(&path, &entry.sha256).await {
                return Ok(path);
            }
        }
        let dir = self.tools.join(&self.manifest.version);
        let path = dir.join(&entry.file);
        if is_good(&path, &entry.sha256).await {
            return Ok(path);
        }
        self.download(entry, &dir, &path).await?;
        Ok(path)
    }

    async fn download(&self, e: &Entry, dir: &Path, path: &Path) -> Result<(), NotReady> {
        tokio::fs::create_dir_all(dir).await.map_err(failed)?;
        let mut resp = reqwest::get(&e.url).await.map_err(failed)?;
        if !resp.status().is_success() {
            return Err(failed(format!("HTTP {}", resp.status().as_u16())));
        }
        let part = path.with_extension("part");
        let mut file = tokio::fs::File::create(&part).await.map_err(failed)?;
        let mut hash = Sha256::new();
        let mut size = 0u64;
        while let Some(chunk) = resp.chunk().await.map_err(failed)? {
            size += chunk.len() as u64;
            if size > MAX_BYTES {
                let _ = tokio::fs::remove_file(&part).await;
                return Err(failed("too big"));
            }
            hash.update(&chunk);
            file.write_all(&chunk).await.map_err(failed)?;
        }
        file.flush().await.map_err(failed)?;
        drop(file);
        if !format!("{:x}", hash.finalize()).eq_ignore_ascii_case(&e.sha256) {
            let _ = tokio::fs::remove_file(&part).await;
            return Err(NotReady::new("bad_checksum"));
        }
        make_runnable(&part).await?;
        tokio::fs::rename(&part, path).await.map_err(failed)
    }
}

#[cfg(unix)]
async fn make_runnable(path: &Path) -> Result<(), NotReady> {
    use std::os::unix::fs::PermissionsExt;
    tokio::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
        .await
        .map_err(failed)
}

#[cfg(not(unix))]
async fn make_runnable(_path: &Path) -> Result<(), NotReady> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_checksum_is_lower_case_hex_of_sha256() {
        assert_eq!(
            sha_of(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn this_build_pins_no_driver_until_the_trial_has_chosen_one() {
        assert!(pinned().entries.is_empty());
    }
}
