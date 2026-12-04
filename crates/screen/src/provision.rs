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

/// How the downloaded file is packed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pack {
    /// The file is the program itself.
    Plain,
    /// A `.tar.gz` with the program and the files beside it.
    TarGz,
    /// A `.zip` with the program and the files beside it.
    Zip,
}

/// One driver file for one platform.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub os: String,
    pub arch: String,
    /// The file's name, in the shipped folder and under `tools/<version>/`.
    pub file: String,
    pub pack: Pack,
    /// The program, relative to the folder the file is unpacked into (the file's own name when plain).
    pub exe: String,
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

const BASE: &str = "https://github.com/trycua/cua/releases/download/cua-driver-rs-v0.53.0/";

fn pinned_entry(os: &str, arch: &str, file: &str, sha256: &str) -> Entry {
    let zip = Path::new(file)
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("zip"));
    Entry {
        os: os.to_owned(),
        arch: arch.to_owned(),
        file: file.to_owned(),
        pack: if zip { Pack::Zip } else { Pack::TarGz },
        exe: if os == "windows" {
            "cua-driver.exe"
        } else {
            "cua-driver"
        }
        .to_owned(),
        url: format!("{BASE}{file}"),
        sha256: sha256.to_owned(),
    }
}

/// The list this build ships with: cua-driver 0.53.0 (the trial #65 chose it; released
/// 2026-11-17). The checksums are the ones in the release's own `checksums.txt`.
pub fn pinned() -> Manifest {
    let mac = "cua-driver-rs-0.53.0-darwin-universal-binary.tar.gz";
    let mac_sum = "2dae2548618c2223461bcd17d211c6e8c0409fef27923b7917755739f0e66a12";
    Manifest {
        version: "0.53.0".to_owned(),
        entries: vec![
            pinned_entry(
                "linux",
                "x86_64",
                "cua-driver-rs-0.53.0-linux-x86_64-binary.tar.gz",
                "fdee86c42b3f1f43916887f05e38cc6b79883668cde55c29ca862abb09db1908",
            ),
            pinned_entry(
                "linux",
                "aarch64",
                "cua-driver-rs-0.53.0-linux-arm64-binary.tar.gz",
                "4dcb9e1cfb3cebc995b99d85ee218978682520eae7dfa552555016e2ea9afbc4",
            ),
            pinned_entry("macos", "aarch64", mac, mac_sum),
            pinned_entry("macos", "x86_64", mac, mac_sum),
            pinned_entry(
                "windows",
                "x86_64",
                "cua-driver-rs-0.53.0-windows-x86_64-binary.zip",
                "5a0cb66baaeb0dbd5ac9efb135d3a3fecbf6383796d556f25122b37cbc58e713",
            ),
            pinned_entry(
                "windows",
                "aarch64",
                "cua-driver-rs-0.53.0-windows-arm64-binary.zip",
                "93cef9716856da3c416fe4097716e8d009e2064b16dacb7b62118944d9f60ea1",
            ),
        ],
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
            if entry.pack == Pack::Plain && is_good(&path, &entry.sha256).await {
                return Ok(path);
            }
        }
        let dir = self.tools.join(&self.manifest.version);
        let path = dir.join(&entry.file);
        if entry.pack == Pack::Plain {
            if !is_good(&path, &entry.sha256).await {
                self.download(entry, &dir, &path).await?;
            }
            return Ok(path);
        }
        let folder = dir.join(format!("{}.d", entry.file));
        let exe = folder.join(&entry.exe);
        let marker = folder.join(".sha256");
        let unpacked = tokio::fs::read_to_string(&marker)
            .await
            .is_ok_and(|m| m.trim().eq_ignore_ascii_case(&entry.sha256));
        if unpacked && tokio::fs::metadata(&exe).await.is_ok() {
            return Ok(exe);
        }
        if !is_good(&path, &entry.sha256).await {
            let shipped = self.shipped.as_ref().map(|d| d.join(&entry.file));
            match shipped {
                Some(from) if is_good(&from, &entry.sha256).await => {
                    tokio::fs::create_dir_all(&dir).await.map_err(failed)?;
                    tokio::fs::copy(&from, &path).await.map_err(failed)?;
                }
                _ => self.download(entry, &dir, &path).await?,
            }
        }
        let (archive, to, pack) = (path.clone(), folder.clone(), entry.pack);
        tokio::task::spawn_blocking(move || unpack(&archive, &to, pack))
            .await
            .map_err(failed)?
            .map_err(failed)?;
        tokio::fs::write(&marker, &entry.sha256)
            .await
            .map_err(failed)?;
        let _ = tokio::fs::remove_file(&path).await;
        Ok(exe)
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
        if e.pack == Pack::Plain {
            make_runnable(&part).await?;
        }
        tokio::fs::rename(&part, path).await.map_err(failed)
    }
}

/// Unpack an archive into `to` (replacing what is there); every file keeps its mode.
fn unpack(archive: &Path, to: &Path, pack: Pack) -> std::io::Result<()> {
    let _ = std::fs::remove_dir_all(to);
    std::fs::create_dir_all(to)?;
    let file = std::fs::File::open(archive)?;
    match pack {
        Pack::TarGz => tar::Archive::new(flate2::read::GzDecoder::new(file)).unpack(to),
        Pack::Zip => zip::ZipArchive::new(file)
            .and_then(|mut z| z.extract(to))
            .map_err(std::io::Error::other),
        Pack::Plain => Ok(()),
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
    fn this_build_pins_cua_driver_0_53_0_for_every_platform_it_knows() {
        let m = pinned();
        assert_eq!(m.version, "0.53.0");
        assert_eq!(m.entries.len(), 6);
        for e in &m.entries {
            assert_eq!(e.sha256.len(), 64, "{}", e.file);
            assert!(e.url.ends_with(&e.file) && e.url.contains("v0.53.0"));
        }
        let win = m.entries.iter().find(|e| e.os == "windows");
        assert_eq!(win.map(|e| e.pack), Some(Pack::Zip));
        assert_eq!(win.map(|e| e.exe.as_str()), Some("cua-driver.exe"));
    }
}
