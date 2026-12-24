//! Getting Cisco's build of the H.264 encoder (FR-scr-21, FR-scr-22): one pinned version, downloaded
//! once into `<data folder>/tools/` as Cisco serves it (bzip2), both files checked against pinned
//! checksums. Only Cisco's own build is used: Cisco pays the patent licence for what it ships, and nothing
//! is installed in the system.

use std::io::Read;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::Error;

/// The pinned version of Cisco's OpenH264 (the `openh264` crate checks the loaded file against Cisco's list too).
pub const VERSION: &str = "2.7.0";
const BASE: &str = "http://ciscobinary.openh264.org/";
/// The most the compressed file may be, in bytes.
const MAX_BYTES: u64 = 8 * 1024 * 1024;

/// The library for one platform.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub os: &'static str,
    pub arch: &'static str,
    /// The name of the unpacked library (the compressed file is this plus `.bz2`).
    pub file: &'static str,
    /// Lower-case hex SHA-256 of the `.bz2` as Cisco serves it.
    pub packed_sha256: &'static str,
    /// Lower-case hex SHA-256 of the library (the one in Cisco's published list).
    pub sha256: &'static str,
}

/// Every platform this build knows.
pub fn pinned() -> Vec<Entry> {
    vec![
        Entry {
            os: "linux",
            arch: "x86_64",
            file: "libopenh264-2.7.0-linux64.8.so",
            packed_sha256: "44ad0dd2c5af2bac84d26f89f2eb4e268708b8739323d15d33837f7221ce4980",
            sha256: "1522f873a482923c5ec018a4415e1866898197528828c50f90fd300c94620df3",
        },
        Entry {
            os: "linux",
            arch: "aarch64",
            file: "libopenh264-2.7.0-linux-arm64.8.so",
            packed_sha256: "74c7a1d02003d80daf2b4bc7bbb02f73e5548debd4c158b495e1f83d80ebd136",
            sha256: "9ac664b0154fd0868491c2a904397b8a05779874c0603b8b1f16ad15de1ffd82",
        },
        Entry {
            os: "macos",
            arch: "aarch64",
            file: "libopenh264-2.7.0-mac-arm64.dylib",
            packed_sha256: "c9f2338359093a3e0628e01717be373c6948994a6070a706d303f052013e2b5f",
            sha256: "2e1ae3cd10c08328ca03a1f304fd2a1a2a7e5658c6d5a8582101a963f7995ef0",
        },
        Entry {
            os: "macos",
            arch: "x86_64",
            file: "libopenh264-2.7.0-mac-x64.dylib",
            packed_sha256: "ad0da308841f532c14eaf6aee7c2284761862c834561ad2b7af1bfaae13b9130",
            sha256: "31d38bcbe9348e9b44ca38dd08fa1e2af79ffce6521276449ef05e3cd39136f4",
        },
    ]
}

fn sha_of(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn not_ready(why: impl std::fmt::Display) -> Error {
    Error::NotReady {
        why: why.to_string(),
    }
}

/// Unpack a bzip2 file, refusing to grow past `MAX_BYTES * 4`.
fn unpack(packed: &[u8]) -> Result<Vec<u8>, Error> {
    let mut out = Vec::new();
    bzip2::read::BzDecoder::new(packed)
        .take(MAX_BYTES * 4)
        .read_to_end(&mut out)
        .map_err(not_ready)?;
    Ok(out)
}

/// Check `packed` against `entry` and give the library inside.
pub fn check_and_unpack(entry: &Entry, packed: &[u8]) -> Result<Vec<u8>, Error> {
    if !sha_of(packed).eq_ignore_ascii_case(entry.packed_sha256) {
        return Err(not_ready(
            "the downloaded file's checksum is not the pinned one",
        ));
    }
    let lib = unpack(packed)?;
    if !sha_of(&lib).eq_ignore_ascii_case(entry.sha256) {
        return Err(not_ready("the library's checksum is not the pinned one"));
    }
    Ok(lib)
}

/// Finds or fetches the encoder library of this platform.
#[derive(Debug, Clone)]
pub struct Provision {
    tools: PathBuf,
    entries: Vec<Entry>,
    os: String,
    arch: String,
    base: String,
}

impl Provision {
    /// `tools` is `<data folder>/tools`.
    pub fn new(tools: PathBuf) -> Self {
        Self {
            tools,
            entries: pinned(),
            os: std::env::consts::OS.to_owned(),
            arch: std::env::consts::ARCH.to_owned(),
            base: BASE.to_owned(),
        }
    }

    /// Fetch from another server (tests use one on this machine).
    #[must_use]
    pub fn with_base(mut self, base: &str) -> Self {
        base.clone_into(&mut self.base);
        self
    }

    /// Pretend to be another platform (tests).
    #[must_use]
    pub fn on(mut self, os: &str, arch: &str) -> Self {
        os.clone_into(&mut self.os);
        arch.clone_into(&mut self.arch);
        self
    }

    fn entry(&self) -> Result<&Entry, Error> {
        self.entries
            .iter()
            .find(|e| e.os == self.os && e.arch == self.arch)
            .ok_or_else(|| not_ready(format!("no encoder for {} {}", self.os, self.arch)))
    }

    /// Where the library of this platform is (or will be) kept.
    pub fn path(&self) -> Result<PathBuf, Error> {
        let e = self.entry()?;
        Ok(self.tools.join(format!("openh264-{VERSION}")).join(e.file))
    }

    /// Whether the library is there and is the pinned one (nothing is downloaded).
    pub async fn is_there(&self) -> bool {
        let (Ok(path), Ok(e)) = (self.path(), self.entry()) else {
            return false;
        };
        tokio::fs::read(path)
            .await
            .is_ok_and(|b| sha_of(&b).eq_ignore_ascii_case(e.sha256))
    }

    /// The path of the library, downloading it first when it is not there.
    pub async fn ensure(&self) -> Result<PathBuf, Error> {
        let path = self.path()?;
        if self.is_there().await {
            return Ok(path);
        }
        let e = self.entry()?.clone();
        let url = format!("{}{}.bz2", self.base, e.file);
        let dir = path.parent().unwrap_or(&self.tools);
        let packed = download(&url, e.packed_sha256, dir).await?;
        let lib = tokio::task::spawn_blocking(move || check_and_unpack(&e, &packed))
            .await
            .map_err(not_ready)??;
        let tmp = path.with_extension("part");
        tokio::fs::write(&tmp, lib).await.map_err(not_ready)?;
        tokio::fs::rename(&tmp, &path).await.map_err(not_ready)?;
        Ok(path)
    }
}

async fn download(url: &str, sha256: &str, dir: &Path) -> Result<Vec<u8>, Error> {
    let path = anybot_update::fetch_pinned(url, sha256, MAX_BYTES, dir, "packed.bz2")
        .await
        .map_err(not_ready)?;
    let bytes = tokio::fs::read(&path).await.map_err(not_ready);
    let _ = tokio::fs::remove_file(&path).await;
    bytes
}

#[cfg(test)]
mod tests {
    use anybot_update::test_support::FakeServer;

    use super::*;

    fn entry_for(packed: &[u8], lib: &[u8]) -> Entry {
        Entry {
            os: "linux",
            arch: "x86_64",
            file: "lib.so",
            packed_sha256: Box::leak(sha_of(packed).into_boxed_str()),
            sha256: Box::leak(sha_of(lib).into_boxed_str()),
        }
    }

    #[test]
    fn pinned_entries_cover_linux_and_mac_and_name_the_pinned_version() {
        let all = pinned();
        for (os, arch) in [
            ("linux", "x86_64"),
            ("linux", "aarch64"),
            ("macos", "aarch64"),
            ("macos", "x86_64"),
        ] {
            let e = all.iter().find(|e| e.os == os && e.arch == arch);
            assert!(e.is_some_and(|e| e.file.contains(VERSION) && e.sha256.len() == 64));
        }
        let p = Provision::new(PathBuf::from("t")).on("windows", "x86_64");
        assert!(p.path().is_err());
    }

    #[test]
    fn a_file_with_the_wrong_checksum_is_refused_at_both_steps() {
        let e = entry_for(b"not bzip2", b"lib");
        let r = check_and_unpack(&e, b"other");
        assert!(matches!(r, Err(Error::NotReady { .. })));
        // right checksum of the packed file, but it is not bzip2 at all
        let r = check_and_unpack(&e, b"not bzip2");
        assert!(matches!(r, Err(Error::NotReady { .. })));
    }

    #[tokio::test]
    async fn a_missing_server_says_why_and_nothing_is_kept() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/stream-prov-test");
        let p = Provision::new(dir.clone()).with_base("http://127.0.0.1:1/");
        assert!(!p.is_there().await);
        let r = p.ensure().await;
        assert!(matches!(r, Err(Error::NotReady { .. })));
        assert!(!p.path().unwrap_or_default().is_file());
    }

    fn packed(lib: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        bzip2::read::BzEncoder::new(lib, bzip2::Compression::fast())
            .read_to_end(&mut out)
            .unwrap();
        out
    }

    // FR-scr-21, FR-scr-22: downloaded once, unpacked beside nothing else, and not again
    #[tokio::test]
    async fn the_library_is_downloaded_once_checked_and_kept() {
        let (lib, srv) = (b"the library", FakeServer::start().await.unwrap());
        let bz2 = packed(lib);
        srv.put("/lib.so.bz2", bz2.clone());
        let dir = anybot_store::scratch::dir("stream-tests", "provision");
        let mut p = Provision::new(dir)
            .with_base(&format!("{}/", srv.base))
            .on("linux", "x86_64");
        p.entries = vec![entry_for(&bz2, lib)];
        let path = p.ensure().await.unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), lib);
        assert_eq!(p.path().unwrap(), path);
        assert!(p.is_there().await);
        assert_eq!(p.ensure().await.unwrap(), path);
        assert_eq!(srv.hits().len(), 1);
        let kept = std::fs::read_dir(path.parent().unwrap()).unwrap().count();
        assert_eq!(kept, 1, "neither the packed file nor a half one is left");
        // a library changed on the disk is not used: the right one is fetched again
        std::fs::write(&path, b"changed").unwrap();
        assert!(!p.is_there().await);
        p.ensure().await.unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), lib);
    }

    #[tokio::test]
    async fn a_library_that_is_not_the_pinned_one_is_never_put_in_place() {
        let srv = FakeServer::start().await.unwrap();
        let bz2 = packed(b"another library");
        srv.put("/lib.so.bz2", bz2.clone());
        let dir = anybot_store::scratch::dir("stream-tests", "provision-wrong");
        let mut p = Provision::new(dir)
            .with_base(&format!("{}/", srv.base))
            .on("linux", "x86_64");
        p.entries = vec![entry_for(&bz2, b"the library")];
        let e = p.ensure().await.unwrap_err();
        assert!(e.to_string().contains("not the pinned one"), "{e}");
        assert!(!p.path().unwrap().exists());
    }
}
