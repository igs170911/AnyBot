//! Package-managed installations update the complete distribution, including its shell.
use super::{Error, Path, PathBuf, Release};

/// A package type is fixed by the local installation, never by the update feed.
pub(crate) fn kind(exe: &Path) -> Option<&'static str> {
    if exe.ends_with("AnyBot.app/Contents/MacOS/anybot-host") {
        return Some("macos-pkg");
    }
    if exe.file_name()?.to_str()? == "anybot-host.exe"
        && exe.with_file_name("anybot-desktop.exe").is_file()
    {
        return Some("windows-setup");
    }
    if exe == Path::new("/usr/lib/anybot/anybot-host") {
        let desktop = exe.with_file_name("anybot-desktop").is_file();
        return Some(match (exe.with_file_name("rpm").is_file(), desktop) {
            (true, true) => "linux-desktop-rpm",
            (true, false) => "linux-rpm",
            (false, true) => "linux-desktop-deb",
            (false, false) => "linux-deb",
        });
    }
    None
}

pub(super) fn current() -> Option<&'static str> {
    kind(&std::env::current_exe().ok()?)
}

pub(super) async fn download(base: &Path, release: &Release, kind: &str) -> Result<PathBuf, Error> {
    static DOWNLOAD: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let _guard = DOWNLOAD.lock().await;
    let entry = release.file_for(kind, std::env::consts::ARCH)?;
    if !release
        .version
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b".+-_".contains(&b))
        || !anybot_update::newer(&release.version, anybot_update::CURRENT)
    {
        return Err(Error::BadList("invalid package version".into()));
    }
    let dir = base.join(&release.version).join("installer");
    anybot_update::fetch_file(entry, &dir).await
}

pub(super) fn open(file: &Path) -> Result<(), Error> {
    #[cfg(target_os = "macos")]
    let command = std::process::Command::new("/usr/bin/open")
        .arg(file)
        .spawn();
    #[cfg(windows)]
    let command = std::process::Command::new(file).spawn();
    #[cfg(any(target_os = "macos", windows))]
    {
        let mut child = command.map_err(|e| Error::Replace(e.to_string()))?;
        std::thread::spawn(move || {
            let _ = child.wait();
        });
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    if !file.is_file() {
        return Err(Error::Replace("missing package".into()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use anybot_update::test_support::FakeServer;

    #[tokio::test]
    async fn selects_the_signed_installer_and_never_the_standalone_host() {
        let server = FakeServer::start().await.unwrap();
        let dir = anybot_store::scratch::path("server-tests", "native-update");
        let arch = std::env::consts::ARCH;
        let app = Path::new("/Applications/AnyBot.app/Contents/MacOS/anybot-host");
        assert_eq!(kind(app), Some("macos-pkg"));
        assert_eq!(kind(Path::new("/opt/anybot")), None);
        let kinds = [
            "macos-pkg",
            "windows-setup",
            "linux-deb",
            "linux-desktop-deb",
            "linux-rpm",
            "linux-desktop-rpm",
        ];
        for (i, k) in kinds.iter().enumerate() {
            let v = format!("99.1.{i}");
            server.publish(&v, &[("macos", arch, b"host"), (k, arch, b"package")]);
            let (_, release) =
                anybot_update::fetch_release(&server.base, &anybot_update::trusted())
                    .await
                    .unwrap();
            let file = download(&dir, &release, k).await.unwrap();
            assert_eq!(std::fs::read(file).unwrap(), b"package");
            let mut bad = release.clone();
            bad.files[1].sha256 = "0".repeat(64);
            assert!(download(&dir, &bad, k).await.is_err());
        }
    }

    // FR-set-27: a package is taken only for a newer version, whose name cannot lead out of the folder
    #[tokio::test]
    async fn a_version_that_is_older_or_a_path_is_refused_and_a_missing_package_is_not_opened() {
        let server = FakeServer::start().await.unwrap();
        let dir = anybot_store::scratch::path("server-tests", "native-refused");
        server.publish(
            "99.2.0",
            &[("linux-deb", std::env::consts::ARCH, b"package")],
        );
        let (_, release) = anybot_update::fetch_release(&server.base, &anybot_update::trusted())
            .await
            .unwrap();
        for version in ["0.0.1", "../99.9.9", "99.9.9/x"] {
            let mut odd = release.clone();
            version.clone_into(&mut odd.version);
            let got = download(&dir, &odd, "linux-deb").await;
            assert!(matches!(got, Err(Error::BadList(_))), "{version}");
        }
        assert!(!dir.exists());
        assert!(download(&dir, &release, "macos-pkg").await.is_err());
        #[cfg(not(any(target_os = "macos", windows)))]
        {
            assert!(open(&dir.join("none.deb")).is_err());
            let file = download(&dir, &release, "linux-deb").await.unwrap();
            assert!(open(&file).is_ok());
        }
    }
}
