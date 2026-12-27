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
    let tools = to.parent().unwrap_or(home);
    tokio::fs::create_dir_all(tools)
        .await
        .map_err(|e| format!("cannot make {}: {e}", tools.display()))?;
    tokio::fs::rename(from, &to)
        .await
        .map_err(|e| format!("cannot put Node.js in {}: {e}", to.display()))?;
    Ok(to.join(inside))
}

#[cfg(test)]
mod tests;
