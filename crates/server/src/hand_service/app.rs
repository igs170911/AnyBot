//! The small `AnyBot Hand.app` of a Mac hand: no window, no Dock icon. macOS
//! ties the Accessibility, Screen Recording and Automation permissions to an
//! app's identity, and a bare command-line program has none that stays.

use std::path::{Path, PathBuf};

/// The app's folder name, inside the hand's data folder.
pub(super) const APP: &str = "AnyBot Hand.app";

/// The identity the permissions attach to.
pub(super) const BUNDLE_ID: &str = "com.anybot.hand";

/// `Info.plist`: a background app (`LSUIElement`) and the sentences macOS shows
/// when it asks the user to allow something.
pub(super) fn info_plist() -> String {
    let apple_events =
        "AnyBot Hand lets the Bots of your AnyBot host control apps on this Mac with AppleScript.";
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
         <plist version=\"1.0\">\n\
         <dict>\n\
         \t<key>CFBundleIdentifier</key>\n\t<string>{BUNDLE_ID}</string>\n\
         \t<key>CFBundleName</key>\n\t<string>AnyBot Hand</string>\n\
         \t<key>CFBundleExecutable</key>\n\t<string>anybot</string>\n\
         \t<key>CFBundlePackageType</key>\n\t<string>APPL</string>\n\
         \t<key>CFBundleVersion</key>\n\t<string>1</string>\n\
         \t<key>CFBundleShortVersionString</key>\n\t<string>{}</string>\n\
         \t<key>LSUIElement</key>\n\t<true/>\n\
         \t<key>NSAppleEventsUsageDescription</key>\n\t<string>{apple_events}</string>\n\
         </dict>\n\
         </plist>\n",
        env!("CARGO_PKG_VERSION"),
    )
}

/// The program inside the app that is the hand.
pub(super) fn program(bundle: &Path) -> PathBuf {
    bundle.join("Contents/MacOS/anybot")
}

/// Lay the app out in `dir`: `Info.plist` and a copy of `exe`.
pub(super) fn lay_out(dir: &Path, exe: &Path) -> std::io::Result<PathBuf> {
    let bundle = dir.join(APP);
    let target = program(&bundle);
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(bundle.join("Contents/Info.plist"), info_plist())?;
    // a new file next to the old one, then renamed over it: a running copy is never half written
    let staging = target.with_extension("new");
    std::fs::copy(exe, &staging)?;
    std::fs::rename(&staging, &target)?;
    Ok(bundle)
}

/// Sign the app ad hoc under its fixed identifier. There is no developer certificate, so the
/// default requirement of an ad hoc signature is the file's hash, and the permissions the user
/// gave would be gone with the next version. The requirement is set to the identifier instead,
/// so a newer build of this same app satisfies what macOS remembered (whether the permission
/// system accepts that is for the hand on a real Mac to show; see the notes of #249).
#[cfg(target_os = "macos")]
fn sign(bundle: &Path) -> std::io::Result<()> {
    let out = std::process::Command::new("/usr/bin/codesign")
        .args(["--force", "--sign", "-", "--identifier", BUNDLE_ID])
        .arg(format!("-r=designated => identifier \"{BUNDLE_ID}\""))
        .arg(bundle)
        .output()?;
    if out.status.success() {
        return Ok(());
    }
    Err(std::io::Error::other(format!(
        "codesign: {}",
        String::from_utf8_lossy(&out.stderr).trim()
    )))
}

/// Make `AnyBot Hand.app` in `dir` from `exe`, signed; returns the app's folder.
#[cfg(target_os = "macos")]
pub(super) fn make(dir: &Path, exe: &Path) -> std::io::Result<PathBuf> {
    let bundle = lay_out(dir, exe)?;
    sign(&bundle)?;
    Ok(bundle)
}

#[cfg(test)]
mod tests {
    use super::*;

    // FR-mach-23
    #[test]
    fn the_plist_makes_a_background_app_with_the_fixed_identity_and_says_why_it_asks() {
        let text = info_plist();
        assert!(text.contains("<key>CFBundleIdentifier</key>\n\t<string>com.anybot.hand</string>"));
        assert!(text.contains("<key>CFBundleExecutable</key>\n\t<string>anybot</string>"));
        assert!(text.contains("<key>LSUIElement</key>\n\t<true/>"));
        assert!(text.contains("NSAppleEventsUsageDescription"));
        assert!(text.starts_with("<?xml"));
        assert!(text.trim_end().ends_with("</plist>"));
    }

    #[test]
    fn the_app_holds_the_plist_and_a_copy_of_the_program() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/server-tests/app");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("anybot-src");
        std::fs::write(&exe, "program").unwrap();
        let bundle = lay_out(&dir, &exe).unwrap();
        assert_eq!(bundle, dir.join(APP));
        assert_eq!(
            std::fs::read_to_string(program(&bundle)).unwrap(),
            "program"
        );
        assert!(bundle.join("Contents/Info.plist").is_file());
        // laying it out again (a newer program) replaces the copy
        std::fs::write(&exe, "newer").unwrap();
        lay_out(&dir, &exe).unwrap();
        assert_eq!(std::fs::read_to_string(program(&bundle)).unwrap(), "newer");
    }
}
