//! The Chromium AnyBot downloads when the machine has none: Chrome for Testing,
//! one pinned version with its checksum per platform, kept in `<data>/browsers/`.

use std::path::{Path, PathBuf};

/// One pinned download.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pin {
    /// The platform's name in the download address (and in the folder the zip holds).
    pub plat: &'static str,
    /// The version.
    pub version: &'static str,
    /// The address of the zip.
    pub url: String,
    /// Lower-case hex SHA-256 of the zip.
    pub sha256: &'static str,
    /// The zip's size in bytes.
    pub size: u64,
}

const VERSION: &str = "158.0.8127.107";

/// (platform, SHA-256, size) of each zip of [`VERSION`], from Chrome for Testing's own list.
const PINS: &[(&str, &str, u64)] = &[
    (
        "linux64",
        "6cd5523dce2a8fe69e1578f36602afcee2ddda3d89ca8030abe25d60929353f7",
        208_053_173,
    ),
    (
        "linux-arm64",
        "18368baabebfa6cef247752a0c2778f431ed03c3940f64befea8b8fe2cee6d10",
        205_800_827,
    ),
    (
        "mac-arm64",
        "e4d6b2ed13ff288fc7500bb6e7398a20c173e74457f8514c0fb930811952f300",
        200_359_156,
    ),
    (
        "mac-x64",
        "49db2fdd120d18f9ca856ddffd1c99e4308ae839e52898c44e1652b0b65a686e",
        213_038_890,
    ),
];

/// The download for this platform, when there is one.
pub fn pin_for(os: &str, arch: &str) -> Option<Pin> {
    let plat = match (os, arch) {
        ("linux", "x86_64") => "linux64",
        ("linux", "aarch64") => "linux-arm64",
        ("macos", "aarch64") => "mac-arm64",
        ("macos", "x86_64") => "mac-x64",
        _ => return None,
    };
    let (plat, sha256, size) = PINS.iter().find(|(p, _, _)| *p == plat).copied()?;
    Some(Pin {
        plat,
        version: VERSION,
        url: format!(
            "https://storage.googleapis.com/chrome-for-testing-public/{VERSION}/{plat}/chrome-{plat}.zip"
        ),
        sha256,
        size,
    })
}

/// The program inside an unpacked `chrome-<plat>` folder.
fn exe_in(folder: &Path) -> Option<PathBuf> {
    [
        "chrome",
        "Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing",
    ]
    .iter()
    .map(|rel| folder.join(rel))
    .find(|p| p.is_file())
}

/// The newest Chromium already downloaded under `browsers`.
pub fn downloaded(browsers: &Path) -> Option<PathBuf> {
    let mut versions: Vec<PathBuf> = std::fs::read_dir(browsers)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| !e.file_name().to_string_lossy().starts_with('.'))
        .filter(|e| !e.file_name().to_string_lossy().ends_with(".tmp"))
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    versions.sort();
    versions.iter().rev().find_map(|v| {
        std::fs::read_dir(v)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with("chrome-"))
            .find_map(|e| exe_in(&e.path()))
    })
}

/// Unpack `zip` into `to` (replacing what is there); every file keeps its mode.
pub(crate) fn unpack(zip: &Path, to: &Path) -> std::io::Result<()> {
    let _ = std::fs::remove_dir_all(to);
    std::fs::create_dir_all(to)?;
    let file = std::fs::File::open(zip)?;
    zip::ZipArchive::new(file)
        .and_then(|mut z| z.extract(to))
        .map_err(std::io::Error::other)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_known_platform_has_a_pin_and_others_have_none() {
        for (os, arch) in [
            ("linux", "x86_64"),
            ("linux", "aarch64"),
            ("macos", "aarch64"),
            ("macos", "x86_64"),
        ] {
            let p = pin_for(os, arch);
            let p = p
                .as_ref()
                .map(|p| (p.sha256.len(), p.url.contains(VERSION)));
            assert_eq!(p, Some((64, true)), "{os} {arch}");
        }
        assert_eq!(pin_for("windows", "x86_64"), None);
        assert_eq!(pin_for("freebsd", "x86_64"), None);
    }

    #[test]
    fn the_downloaded_program_is_found_and_half_unpacked_folders_are_not() {
        let dir = anybot_store::scratch::path("browser-chrome", "found");
        assert_eq!(downloaded(&dir), None);
        let half = dir.join("1.0-linux64.tmp/chrome-linux64");
        assert!(std::fs::create_dir_all(&half).is_ok());
        assert!(std::fs::write(half.join("chrome"), b"x").is_ok());
        assert_eq!(downloaded(&dir), None);
        let old = dir.join("1.0-linux64/chrome-linux64");
        let new = dir.join("2.0-linux64/chrome-linux64");
        for f in [&old, &new] {
            assert!(std::fs::create_dir_all(f).is_ok());
            assert!(std::fs::write(f.join("chrome"), b"x").is_ok());
        }
        assert_eq!(downloaded(&dir), Some(new.join("chrome")));
    }
}
