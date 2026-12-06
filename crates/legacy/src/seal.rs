//! The old version's key and how it sealed things: AES-256-GCM, a 12-byte nonce in front, `enc:v1:` and hex in `state.json`.

use std::path::Path;
use std::process::Command;

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use serde_json::Value;
use zeroize::Zeroizing;

/// What marks a sealed value in `state.json`.
pub const SEALED: &str = "enc:v1:";
/// Associated data of the values in `state.json`.
pub const STATE_AAD: &[u8] = b"anybot-state-v1";
/// Associated data of `vault.bin`.
pub const VAULT_AAD: &[u8] = b"anybot-vault-v1";

/// The old 32-byte key.
pub type OldKey = Zeroizing<[u8; 32]>;

/// Where the old key may be found.
pub trait OldKeys: Send + Sync {
    /// The key of the folder, if there is one to be had.
    fn find(&self, folder: &Path) -> Option<OldKey>;
}

/// As the old version looked: `vault.key` in the folder, then the system
/// keyring (Linux `secret-tool`, macOS `security`).
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemKeys;

impl OldKeys for SystemKeys {
    fn find(&self, folder: &Path) -> Option<OldKey> {
        if let Some(k) = from_file(folder) {
            return Some(k);
        }
        let out = keyring_command().output().ok()?;
        if !out.status.success() {
            return None;
        }
        let text = Zeroizing::new(String::from_utf8_lossy(&out.stdout).into_owned());
        key_from_hex(&text)
    }
}

/// Only `vault.key` in the folder (tests: never the keyring).
#[derive(Debug, Clone, Copy, Default)]
pub struct FileKeys;

impl OldKeys for FileKeys {
    fn find(&self, folder: &Path) -> Option<OldKey> {
        from_file(folder)
    }
}

fn from_file(folder: &Path) -> Option<OldKey> {
    let text = Zeroizing::new(std::fs::read_to_string(folder.join("vault.key")).ok()?);
    key_from_hex(&text)
}

#[cfg(target_os = "macos")]
fn keyring_command() -> Command {
    let mut c = Command::new("security");
    c.args([
        "find-generic-password",
        "-s",
        "AnyBot vault key",
        "-a",
        "anybot",
        "-w",
    ]);
    c
}

#[cfg(not(target_os = "macos"))]
fn keyring_command() -> Command {
    let mut c = Command::new("secret-tool");
    c.env("LC_ALL", "C.UTF-8")
        .args(["lookup", "application", "anybot", "kind", "vault-key"]);
    c
}

fn unhex(s: &str) -> Option<Vec<u8>> {
    let s = s.trim();
    if !s.is_ascii() || !s.len().is_multiple_of(2) {
        return None;
    }
    (0..s.len() / 2)
        .map(|i| u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok())
        .collect()
}

/// A 32-byte key written as 64 hex digits.
pub fn key_from_hex(text: &str) -> Option<OldKey> {
    let bytes = Zeroizing::new(unhex(text)?);
    let arr: [u8; 32] = bytes.as_slice().try_into().ok()?;
    Some(Zeroizing::new(arr))
}

/// Open nonce‖ciphertext‖tag with `aad`.
pub fn open_bytes(key: &OldKey, sealed: &[u8], aad: &[u8]) -> Option<Zeroizing<Vec<u8>>> {
    if sealed.len() < 12 {
        return None;
    }
    let cipher = Aes256Gcm::new_from_slice(key.as_slice()).ok()?;
    let (nonce, body) = sealed.split_at(12);
    let plain = cipher
        .decrypt(Nonce::from_slice(nonce), Payload { msg: body, aad })
        .ok()?;
    Some(Zeroizing::new(plain))
}

/// Open one `enc:v1:` value of `state.json`.
pub fn open_text(key: &OldKey, sealed: &str) -> Option<Zeroizing<String>> {
    let bytes = unhex(sealed.strip_prefix(SEALED)?)?;
    let plain = open_bytes(key, &bytes, STATE_AAD)?;
    String::from_utf8(plain.to_vec()).ok().map(Zeroizing::new)
}

/// Open every sealed value in `v`, in place. One that cannot be opened (no
/// key, wrong key) becomes empty; returns how many could not be opened.
pub fn open_all(v: &mut Value, key: Option<&OldKey>) -> usize {
    match v {
        Value::String(s) if s.starts_with(SEALED) => {
            match key.and_then(|k| open_text(k, s)) {
                Some(plain) => *s = plain.to_string(),
                None => {
                    s.clear();
                    s.push_str(LOCKED);
                    return 1;
                }
            }
            0
        }
        Value::Array(a) => a.iter_mut().map(|x| open_all(x, key)).sum(),
        Value::Object(o) => o.values_mut().map(|x| open_all(x, key)).sum(),
        _ => 0,
    }
}

/// What a value that could not be opened is left as.
pub const LOCKED: &str = "\u{0}locked";

/// Seal `plain` the way the old version did (for building test folders).
#[cfg(any(test, feature = "test-support"))]
pub fn seal_text(key: &OldKey, plain: &str, nonce: [u8; 12]) -> String {
    let mut out = nonce.to_vec();
    out.extend(seal_bytes(key, plain.as_bytes(), STATE_AAD, nonce));
    let hex: String = out.iter().map(|b| format!("{b:02x}")).collect();
    format!("{SEALED}{hex}")
}

/// AES-256-GCM ciphertext‖tag of `plain` (for building test folders).
#[cfg(any(test, feature = "test-support"))]
pub fn seal_bytes(key: &OldKey, plain: &[u8], aad: &[u8], nonce: [u8; 12]) -> Vec<u8> {
    Aes256Gcm::new_from_slice(key.as_slice())
        .ok()
        .and_then(|c| {
            c.encrypt(Nonce::from_slice(&nonce), Payload { msg: plain, aad })
                .ok()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key() -> OldKey {
        Zeroizing::new([7u8; 32])
    }

    // FR-mig-3: a value sealed by the old version opens with its key
    #[test]
    fn sealed_text_opens_with_the_key_only() {
        let sealed = seal_text(&key(), "sk-abc", [1; 12]);
        assert_eq!(open_text(&key(), &sealed).unwrap().as_str(), "sk-abc");
        assert!(open_text(&Zeroizing::new([8u8; 32]), &sealed).is_none());
    }

    #[test]
    fn open_all_counts_what_stays_locked() {
        let sealed = seal_text(&key(), "tok", [2; 12]);
        let mut v = serde_json::json!({ "a": &sealed, "b": [&sealed, "plain"] });
        assert_eq!(open_all(&mut v.clone(), Some(&key())), 0);
        assert_eq!(open_all(&mut v, None), 2);
        assert_eq!(v["a"], LOCKED);
        assert_eq!(v["b"][1], "plain");
    }

    #[test]
    fn a_key_file_is_64_hex_digits() {
        assert!(key_from_hex(&"ab".repeat(32)).is_some());
        assert!(key_from_hex("abc").is_none());
        assert!(key_from_hex(&"zz".repeat(32)).is_none());
    }
}
