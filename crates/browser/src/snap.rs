//! A browser packed as a snap (Ubuntu's Chromium). The system lets it write to its own folder and to the plain folders
//! of the home, not to a hidden one: with its profile in AnyBot's data folder (`~/.local/share/anybot`) it ends at once.
//! Its profiles are kept in the folder it has for its own files instead.

use std::path::{Path, PathBuf};

/// The snap that `exe` starts, when it is one: `chromium` for `/snap/bin/chromium` (and `/snap/bin/chromium.driver`).
fn name_of(exe: &Path) -> Option<&str> {
    let program = exe.strip_prefix("/snap/bin").ok()?.to_str()?;
    program.split('.').next().filter(|n| !n.is_empty())
}

/// Where the profiles of the browser `exe` go in the home folder `home` when it is a snap: a folder for the data folder
/// `data`, so that two AnyBots of one person do not share them. `None` for any other browser.
pub(crate) fn profiles(exe: &Path, home: &Path, data: &Path) -> Option<PathBuf> {
    let common = home.join("snap").join(name_of(exe)?).join("common");
    let of: String = data
        .to_string_lossy()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .collect();
    Some(common.join("anybot").join(of.trim_matches('-')))
}

#[cfg(test)]
mod tests {
    use super::*;

    // INV-br-5
    #[test]
    fn a_snap_keeps_its_profiles_where_it_may_write_and_other_browsers_in_the_data_folder() {
        let (home, data) = (
            Path::new("/home/u"),
            Path::new("/home/u/.local/share/anybot"),
        );
        let at = |exe: &str| profiles(Path::new(exe), home, data);
        let common = home.join("snap/chromium/common/anybot/home-u--local-share-anybot");
        assert_eq!(at("/snap/bin/chromium"), Some(common.clone()));
        assert_eq!(at("/snap/bin/chromium.driver"), Some(common));
        for exe in [
            "/usr/bin/chromium",
            "/opt/google/chrome/chrome",
            "/snap/bin",
        ] {
            assert_eq!(at(exe), None, "{exe}");
        }
        let other = profiles(Path::new("/snap/bin/chromium"), home, Path::new("/srv/bot"));
        assert_ne!(other, at("/snap/bin/chromium"));
    }
}
