//! What `sign-release` does (the program in `src/bin/` only passes its arguments here).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use aws_lc_rs::rand::SystemRandom;
use aws_lc_rs::signature::{Ed25519KeyPair, KeyPair};
use sha2::{Digest, Sha256};

use crate::fetch::file_name;
use crate::release::hex;
use crate::{FileEntry, Release, release_text, sign};

/// Do what `args` say; what to print.
pub fn run(args: &[String]) -> Result<String, String> {
    let mut opts: BTreeMap<&str, &str> = BTreeMap::new();
    let mut programs = Vec::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if let Some(name) = a.strip_prefix("--") {
            let value = it.next().ok_or(format!("--{name} needs a value"))?;
            opts.insert(name, value);
        } else {
            programs.push(a.as_str());
        }
    }
    if let Some(path) = opts.get("new-key") {
        return new_key(Path::new(path));
    }
    let need = |k: &str| opts.get(k).copied().ok_or(format!("--{k} is missing"));
    // `--key none`: a list the installers read (its checksums) and AnyBot's own update refuses
    let key = match need("key")? {
        "none" => None,
        path => Some(std::fs::read(path).map_err(|e| format!("cannot read the key: {e}"))?),
    };
    let version = need("version")?;
    let base = need("base")?.trim_end_matches('/');
    let out = PathBuf::from(need("out")?);
    let mut notes = BTreeMap::new();
    for (opt, lang) in [("notes-zh", "zh-TW"), ("notes-en", "en")] {
        if let Some(p) = opts.get(opt) {
            let text = std::fs::read_to_string(p).map_err(|e| format!("{p}: {e}"))?;
            notes.insert(lang.to_owned(), text);
        }
    }
    let files = programs
        .iter()
        .map(|p| entry(p, base, version))
        .collect::<Result<Vec<_>, _>>()?;
    let release = Release {
        version: version.to_owned(),
        date: opts.get("date").copied().unwrap_or_default().to_owned(),
        notes,
        files,
    };
    let text = release_text(&release);
    let sig = key
        .map(|k| sign(&k, &text).map_err(|e| e.to_string()))
        .transpose()?;
    if let Some(required) = opts.get("require-key") {
        if *required != "release" || version != crate::CURRENT {
            return Err("expected the current release version and release key".into());
        }
        crate::Signed {
            text: text.clone(),
            sig: sig.clone().unwrap_or_default(),
        }
        .open(&[crate::keys::RELEASE])
        .map_err(|e| e.to_string())?;
    }
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    std::fs::write(out.join("latest.json"), &text).map_err(|e| e.to_string())?;
    if let Some(sig) = sig {
        std::fs::write(out.join("latest.json.sig"), sig).map_err(|e| e.to_string())?;
    }
    Ok(format!("wrote {}", out.join("latest.json").display()))
}

/// `os:arch:path` as the list names it.
fn entry(spec: &str, base: &str, version: &str) -> Result<FileEntry, String> {
    let mut parts = spec.splitn(3, ':');
    let (Some(os), Some(arch), Some(path)) = (parts.next(), parts.next(), parts.next()) else {
        return Err(format!("{spec}: write it as os:arch:program"));
    };
    let bytes = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    Ok(FileEntry {
        os: os.to_owned(),
        arch: arch.to_owned(),
        url: format!("{base}/{version}/{}", file_name(os, arch)),
        sha256: hex(&Sha256::digest(&bytes)),
        size: bytes.len() as u64,
    })
}

fn new_key(path: &Path) -> Result<String, String> {
    if path.exists() {
        return Err(format!("{} is already there", path.display()));
    }
    let doc = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).map_err(|e| e.to_string())?;
    let pair = Ed25519KeyPair::from_pkcs8(doc.as_ref()).map_err(|e| e.to_string())?;
    write_private(path, doc.as_ref()).map_err(|e| e.to_string())?;
    Ok(format!("public key: {}", hex(pair.public_key().as_ref())))
}

#[cfg(unix)]
fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?
        .write_all(bytes)
}

#[cfg(not(unix))]
fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    std::fs::write(path, bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{PublicKey, Signed};

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| (*x).to_owned()).collect()
    }

    fn unhex32(text: &str) -> [u8; 32] {
        let mut out = [0u8; 32];
        for (i, b) in out.iter_mut().enumerate() {
            *b = u8::from_str_radix(&text[i * 2..i * 2 + 2], 16).unwrap();
        }
        out
    }

    #[test]
    fn a_new_key_signs_a_list_that_its_public_half_opens() {
        let d = anybot_store::scratch::dir("update-tests", "sign");
        let key = d.join("release.key");
        let said = run(&s(&["--new-key", key.to_str().unwrap()])).unwrap();
        let public = PublicKey(unhex32(said.trim_start_matches("public key: ")));
        assert!(run(&s(&["--new-key", key.to_str().unwrap()])).is_err());
        let program = d.join("anybot");
        std::fs::write(&program, "program").unwrap();
        let notes = d.join("notes.md");
        std::fs::write(&notes, "- faster").unwrap();
        let out = d.join("out");
        let spec = format!("linux:x86_64:{}", program.display());
        run(&s(&[
            "--key",
            key.to_str().unwrap(),
            "--version",
            "0.2.0",
            "--base",
            "http://h/r/",
            "--out",
            out.to_str().unwrap(),
            "--notes-en",
            notes.to_str().unwrap(),
            &spec,
        ]))
        .unwrap();
        let refused = d.join("not-released");
        assert!(
            run(&s(&[
                "--key",
                key.to_str().unwrap(),
                "--version",
                crate::CURRENT,
                "--base",
                "https://example.test",
                "--out",
                refused.to_str().unwrap(),
                "--require-key",
                "release",
                &spec,
            ]))
            .is_err()
        );
        assert!(!refused.exists());
        let signed = Signed {
            text: std::fs::read_to_string(out.join("latest.json")).unwrap(),
            sig: std::fs::read_to_string(out.join("latest.json.sig")).unwrap(),
        };
        let r = signed.open(&[public]).unwrap();
        assert_eq!(r.version, "0.2.0");
        assert_eq!(r.notes["en"], "- faster");
        let f = r.file_for("linux", "x86_64").unwrap();
        assert_eq!(f.url, "http://h/r/0.2.0/anybot-linux-x86_64");
        assert_eq!(f.size, 7);
        // without a key: the list alone, an installer named with its ending
        let plain = d.join("unsigned");
        let setup = spec.replacen("linux:", "windows-setup:", 1);
        run(&s(&[
            "--key",
            "none",
            "--version",
            "0.2.0",
            "--base",
            "http://h/r",
            "--out",
            plain.to_str().unwrap(),
            &setup,
        ]))
        .unwrap();
        let list: Release =
            serde_json::from_str(&std::fs::read_to_string(plain.join("latest.json")).unwrap())
                .unwrap();
        assert_eq!(
            list.files[0].url,
            "http://h/r/0.2.0/anybot-windows-setup-x86_64.exe"
        );
        assert!(!plain.join("latest.json.sig").exists());
        assert!(run(&s(&["--version"])).is_err());
        assert!(run(&s(&["--key", key.to_str().unwrap()])).is_err());
        assert!(entry("linux-only", "b", "1").is_err());
    }
}
