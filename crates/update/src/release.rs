//! The release list (`latest.json`): what it holds, its signature, and which version is newer.

use std::collections::BTreeMap;

use aws_lc_rs::signature::{ED25519, Ed25519KeyPair, UnparsedPublicKey};
use serde::{Deserialize, Serialize};

use crate::{Error, PublicKey, Result};

/// One program of a release: for one system and processor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileEntry {
    /// `linux`, `macos`…, as Rust names it.
    pub os: String,
    /// `x86_64`, `aarch64`…
    pub arch: String,
    /// Where to get it.
    pub url: String,
    /// Lower-case hex of its SHA-256.
    pub sha256: String,
    /// Its size in bytes.
    pub size: u64,
}

/// One release of AnyBot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Release {
    /// `0.2.0`.
    pub version: String,
    /// The day it came out, `2026-12-20`.
    #[serde(default)]
    pub date: String,
    /// What changed, as Markdown, by language (`zh-TW`, `en`).
    #[serde(default)]
    pub notes: BTreeMap<String, String>,
    /// The programs.
    pub files: Vec<FileEntry>,
}

impl Release {
    /// The program for `os` and `arch`.
    pub fn file_for(&self, os: &str, arch: &str) -> Result<&FileEntry> {
        self.files
            .iter()
            .find(|f| f.os == os && f.arch == arch)
            .ok_or_else(|| Error::NoFile(format!("{os} {arch}")))
    }
}

/// The release list as it came, with its signature: kept as it is, so a
/// hand can check it again with its own copy of the key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Signed {
    /// The exact text of `latest.json`.
    pub text: String,
    /// Lower-case hex of the Ed25519 signature of `text`.
    pub sig: String,
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    let text = text.trim();
    if !text.len().is_multiple_of(2) {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(text.get(i..i + 2)?, 16).ok())
        .collect()
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

impl Signed {
    /// Check the signature against `keys`, then read the list. Nothing in an
    /// unsigned list is looked at.
    pub fn open(&self, keys: &[PublicKey]) -> Result<Release> {
        let sig = unhex(&self.sig).ok_or(Error::BadSignature)?;
        let good = keys.iter().any(|k| {
            UnparsedPublicKey::new(&ED25519, k.0)
                .verify(self.text.as_bytes(), &sig)
                .is_ok()
        });
        if !good {
            return Err(Error::BadSignature);
        }
        let release: Release =
            serde_json::from_str(&self.text).map_err(|e| Error::BadList(e.to_string()))?;
        if parse_version(&release.version).is_none() {
            return Err(Error::BadList(format!("version {}", release.version)));
        }
        let bad = release
            .files
            .iter()
            .find(|f| f.sha256.len() != 64 || unhex(&f.sha256).is_none());
        if let Some(f) = bad {
            return Err(Error::BadList(format!("sha256 of {} {}", f.os, f.arch)));
        }
        Ok(release)
    }
}

/// Sign `text` with the key in `pkcs8` (the bytes `sign-release --new-key` wrote).
pub fn sign(pkcs8: &[u8], text: &str) -> Result<String> {
    let pair = Ed25519KeyPair::from_pkcs8(pkcs8)
        .map_err(|e| Error::BadList(format!("signing key: {e}")))?;
    Ok(hex(pair.sign(text.as_bytes()).as_ref()))
}

/// The text of a release list (pretty JSON, what gets signed).
pub fn release_text(release: &Release) -> String {
    serde_json::to_string_pretty(release).unwrap_or_default()
}

/// `1.2.3` as numbers; a `-suffix` is ignored.
fn parse_version(v: &str) -> Option<Vec<u64>> {
    let core = v.trim().trim_start_matches('v');
    let core = core.split(['-', '+']).next()?;
    let parts: Option<Vec<u64>> = core.split('.').map(|p| p.parse().ok()).collect();
    parts.filter(|p| !p.is_empty() && p.len() <= 4)
}

/// Whether `candidate` is a later version than `current`.
pub fn newer(candidate: &str, current: &str) -> bool {
    match (parse_version(candidate), parse_version(current)) {
        (Some(a), Some(b)) => {
            let n = a.len().max(b.len());
            let pad = |v: Vec<u64>| {
                let mut v = v;
                v.resize(n, 0);
                v
            };
            pad(a) > pad(b)
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{test_key, test_pkcs8};

    fn release() -> Release {
        Release {
            version: "0.2.0".into(),
            date: "2026-12-20".into(),
            notes: BTreeMap::from([("en".to_owned(), "- faster".to_owned())]),
            files: vec![FileEntry {
                os: "linux".into(),
                arch: "x86_64".into(),
                url: "http://x/anybot".into(),
                sha256: "ab".repeat(32),
                size: 3,
            }],
        }
    }

    fn signed(text: &str) -> Signed {
        Signed {
            text: text.to_owned(),
            sig: sign(&test_pkcs8(), text).unwrap(),
        }
    }

    // FR-set-26
    #[test]
    fn a_list_signed_by_a_trusted_key_opens_and_names_the_program_of_each_system() {
        let s = signed(&release_text(&release()));
        let r = s.open(&[test_key()]).unwrap();
        assert_eq!(r, release());
        assert_eq!(r.file_for("linux", "x86_64").unwrap().size, 3);
        assert_eq!(
            r.file_for("macos", "aarch64"),
            Err(Error::NoFile("macos aarch64".into()))
        );
    }

    // FR-set-26
    #[test]
    fn a_changed_list_another_key_or_a_broken_signature_is_refused() {
        let mut s = signed(&release_text(&release()));
        s.text = s.text.replace("0.2.0", "9.9.9");
        assert_eq!(s.open(&[test_key()]), Err(Error::BadSignature));
        let s = signed(&release_text(&release()));
        assert_eq!(s.open(&[]), Err(Error::BadSignature));
        let other = PublicKey([7; 32]);
        assert_eq!(s.open(&[other]), Err(Error::BadSignature));
        let broken = Signed {
            sig: "zz".into(),
            ..s.clone()
        };
        assert_eq!(broken.open(&[test_key()]), Err(Error::BadSignature));
        // a second key that matches is enough
        assert!(s.open(&[other, test_key()]).is_ok());
    }

    #[test]
    fn a_signed_list_that_is_not_a_release_is_still_refused() {
        let s = signed("{\"version\":\"soon\",\"files\":[]}");
        assert!(matches!(s.open(&[test_key()]), Err(Error::BadList(_))));
        let mut r = release();
        r.files[0].sha256 = "short".into();
        let s = signed(&release_text(&r));
        assert!(matches!(s.open(&[test_key()]), Err(Error::BadList(_))));
        let s = signed("not json");
        assert!(matches!(s.open(&[test_key()]), Err(Error::BadList(_))));
        assert!(sign(b"not a key", "x").is_err());
    }

    #[test]
    fn versions_compare_as_numbers() {
        assert!(newer("0.2.0", "0.1.0"));
        assert!(newer("0.10.0", "0.9.9"));
        assert!(newer("1.0", "0.9.9"));
        assert!(newer("v0.1.1", "0.1.0"));
        assert!(!newer("0.1.0", "0.1.0"));
        assert!(!newer("0.1.0-rc1", "0.1.0"));
        assert!(!newer("0.0.9", "0.1.0"));
        assert!(!newer("soon", "0.1.0"));
        assert!(!newer("0.2.0", "?"));
        assert!(newer("0.1.0.1", "0.1"));
    }
}
