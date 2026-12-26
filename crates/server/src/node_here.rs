//! AnyBot's own Node.js (what connects Claude Code and Codex runs on it): one pinned version from its publisher,
//! checked, put in `~/AnyBot/.tools/node` when this computer has none new enough. No password, no PATH change, the
//! computer's own is left alone. The host (`needs_start`), 「安裝」 and `install.sh` all get it here.

use std::path::{Path, PathBuf};

use anybot_core::needs::{NODE_DIR, NODE_NPX_CMD};
use anybot_screen::{Entry, Manifest, NotReady, Pack, Provision};

/// Node.js 24 (long-term support). The checksums are the ones in the release's own `SHASUMS256.txt`.
const VERSION: &str = "24.24.0";
const FILES: [(&str, &str, &str, &str); 6] = [
    (
        "linux",
        "x86_64",
        "linux-x64.tar.gz",
        "dde10a3a9dc4b3a942ecd0aef322dd9ed3ad869eebe7988cfba8101efd6ea937",
    ),
    (
        "linux",
        "aarch64",
        "linux-arm64.tar.gz",
        "b6f6681e3560e4d61ffbcd6686e25640624276f4b6b28015647bbeee0fb9a5a8",
    ),
    (
        "macos",
        "x86_64",
        "darwin-x64.tar.gz",
        "584e8ea7a28ae61bd74d550c23883026b6febf7c0def35588a0ff62128875272",
    ),
    (
        "macos",
        "aarch64",
        "darwin-arm64.tar.gz",
        "a729e07b7a04780eaf657544ab0a6d6c25a64a06f835cbc4caf50d9fe4126e14",
    ),
    (
        "windows",
        "x86_64",
        "win-x64.zip",
        "97cde0e6f2bfc44422cdb37ea507ca06f257b8bd70852ee532d44684e46561fc",
    ),
    (
        "windows",
        "aarch64",
        "win-arm64.zip",
        "e182bd1026a6811c5ef22d8380dcc0bbb78006f752ee911f830f9b418e0da22f",
    ),
];

/// The program inside the unpacked folder.
fn program(os: &str) -> &'static str {
    if os == "windows" {
        "node.exe"
    } else {
        "bin/node"
    }
}

fn pinned() -> Manifest {
    let entry = |(os, arch, end, sha256): &(&str, &str, &str, &str)| {
        let file = format!("node-v{VERSION}-{end}");
        let zip = *os == "windows";
        let folder = file.trim_end_matches(if zip { ".zip" } else { ".tar.gz" });
        Entry {
            os: (*os).to_owned(),
            arch: (*arch).to_owned(),
            pack: if zip { Pack::Zip } else { Pack::TarGz },
            exe: format!("{folder}/{}", program(os)),
            url: format!("https://nodejs.org/dist/v{VERSION}/{file}"),
            sha256: (*sha256).to_owned(),
            file,
        }
    };
    Manifest {
        version: VERSION.to_owned(),
        entries: FILES.iter().map(entry).collect(),
    }
}

/// Put it in for the person whose home folder is `home`; the program, or why not (English, for the log).
pub(crate) async fn install(home: &Path) -> Result<PathBuf, String> {
    let work = home.join(NODE_DIR).with_file_name("get");
    let got = Provision::new(work.clone(), None, pinned());
    let done = place(&got, home).await;
    let _ = tokio::fs::remove_dir_all(&work).await;
    done
}

/// The same for the command line (`install.sh`).
pub fn install_node() -> Result<PathBuf, String> {
    let home = std::env::home_dir().ok_or("no home folder")?;
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?
        .block_on(install(&home))
}

fn said(n: NotReady) -> String {
    match n.params["why"].as_str() {
        Some(why) => format!("{}: {why}", n.code),
        None => n.code,
    }
}

/// Unpack what `got` brings, see that it runs here, and only then let it take the place of the one before.
async fn place(got: &Provision, home: &Path) -> Result<PathBuf, String> {
    let exe = got.ensure().await.map_err(said)?;
    let ran = tokio::process::Command::new(&exe)
        .arg("--version")
        .output()
        .await;
    if !ran.is_ok_and(|o| o.status.success()) {
        return Err("the downloaded Node.js does not run on this computer".to_owned());
    }
    let inside = Path::new(program(std::env::consts::OS));
    let from = exe
        .ancestors()
        .nth(inside.components().count())
        .ok_or("no folder in the download")?;
    if cfg!(windows) {
        // what npx starts looks for `node` on the PATH, which here is not ours to change
        let text = "@echo off\r\nset \"PATH=%~dp0;%PATH%\"\r\n\"%~dp0npx.cmd\" %*\r\n";
        std::fs::write(from.join(NODE_NPX_CMD), text).map_err(|e| e.to_string())?;
    }
    let to = home.join(NODE_DIR);
    let _ = tokio::fs::remove_dir_all(&to).await;
    tokio::fs::rename(from, &to)
        .await
        .map_err(|e| format!("cannot put Node.js in {}: {e}", to.display()))?;
    Ok(to.join(inside))
}

#[cfg(test)]
mod tests {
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
}
