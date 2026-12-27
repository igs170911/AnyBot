//! Node.js of AnyBot's own: the pinned list, and putting a download in its place.

use super::*;
use sha2::{Digest, Sha256};

#[test]
fn every_system_a_release_is_made_for_has_its_node() {
    let all = pinned().entries;
    for (os, arch) in [
        ("linux", "x86_64"),
        ("linux", "aarch64"),
        ("macos", "x86_64"),
        ("macos", "aarch64"),
        ("windows", "x86_64"),
    ] {
        let e = all.iter().find(|e| e.os == os && e.arch == arch).unwrap();
        assert!(e.sha256.len() == 64 && e.url.ends_with(&e.file), "{e:?}");
        assert!(e.exe.starts_with("node-v24."), "{e:?}");
    }
}

/// A download with a Node.js that does `body`, as if it had come from its publisher.
fn download(dir: &Path, body: &str) -> Provision {
    let bin = dir.join("make/node-x/bin");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::write(bin.join("node"), format!("#!/bin/sh\n{body}\n")).unwrap();
    let shipped = dir.join("shipped");
    std::fs::create_dir_all(&shipped).unwrap();
    let made = std::process::Command::new("sh")
        .args([
            "-c",
            "chmod +x \"$1/node-x/bin/node\" && tar -czf \"$2/n.tar.gz\" -C \"$1\" node-x",
            "sh",
        ])
        .args([dir.join("make"), shipped.clone()])
        .status();
    assert!(made.unwrap().success());
    let bytes = std::fs::read(shipped.join("n.tar.gz")).unwrap();
    let entry = Entry {
        os: std::env::consts::OS.into(),
        arch: std::env::consts::ARCH.into(),
        file: "n.tar.gz".into(),
        pack: Pack::TarGz,
        exe: "node-x/bin/node".into(),
        url: "http://127.0.0.1:9/n".into(),
        sha256: format!("{:x}", Sha256::digest(bytes)),
    };
    let manifest = Manifest {
        version: "1".into(),
        entries: vec![entry],
    };
    Provision::new(dir.join("home/AnyBot/.tools/get"), Some(shipped), manifest)
}

#[tokio::test]
async fn one_that_runs_takes_the_place_and_one_that_does_not_leaves_what_was_there() {
    let dir = anybot_store::scratch::path("server-tests", "node-here");
    let _ = std::fs::remove_dir_all(&dir);
    let home = dir.join("home");
    let node = place(&download(&dir.join("a"), "echo v24.0.0"), &home)
        .await
        .unwrap();
    assert_eq!(node, home.join("AnyBot/.tools/node/bin/node"));
    let before = std::fs::read_to_string(&node).unwrap();
    let why = place(&download(&dir.join("b"), "exit 1"), &home)
        .await
        .unwrap_err();
    assert!(why.contains("does not run"), "{why}");
    assert_eq!(std::fs::read_to_string(&node).unwrap(), before);
}

// the first start on a new computer: nothing of AnyBot's is in the home folder yet
#[tokio::test]
async fn it_is_put_in_a_home_folder_that_has_nothing_of_anybots_yet() {
    let dir = anybot_store::scratch::path("server-tests", "node-here-new");
    let _ = std::fs::remove_dir_all(&dir);
    let home = dir.join("home");
    let got = download(&dir.join("a"), "echo v24.0.0");
    assert!(!home.join("AnyBot").exists());
    assert_eq!(
        place(&got, &home).await,
        Ok(home.join("AnyBot/.tools/node/bin/node"))
    );
}
