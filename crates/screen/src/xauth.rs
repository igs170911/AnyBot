//! The X11 cookie handed to the driver: the driver's own lookup can pick another entry of the same display
//! (an xrdp session writes a hostname entry and a local one with different cookies), so the cookie our own
//! connection uses is written once more as a wildcard entry in a file of ours, and the driver gets `XAUTHORITY`.

use std::path::Path;

use x11rb_protocol::parse_display::parse_display;
use x11rb_protocol::xauth::{Family, get_auth};

/// The name of the file the cookie is written to.
const FILE: &str = "xauthority";
/// The family of an entry that matches every address (`FamilyWild`).
const WILD: u16 = 0xffff;

/// One `.Xauthority` entry that matches any address of display `number`.
fn wild_entry(number: &str, name: &[u8], data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&WILD.to_be_bytes());
    for field in [&[][..], number.as_bytes(), name, data] {
        let len = u16::try_from(field.len()).unwrap_or(u16::MAX);
        out.extend_from_slice(&len.to_be_bytes());
        out.extend_from_slice(&field[..usize::from(len)]);
    }
    out
}

fn hostname() -> Vec<u8> {
    std::fs::read_to_string("/proc/sys/kernel/hostname")
        .map(|h| h.trim().as_bytes().to_vec())
        .unwrap_or_default()
}

/// Writes the cookie of display `display` (`None`: the one this program was started on) into `dir` and
/// gives the variable that points the driver at it; nothing when the display is remote or needs no cookie.
pub fn for_driver(display: Option<&str>, dir: &Path) -> Option<(String, String)> {
    let parsed = parse_display(display).ok()?;
    if !parsed.host.is_empty() {
        return None;
    }
    let (name, data) = get_auth(Family::LOCAL, &hostname(), parsed.display).ok()??;
    let path = dir.join(FILE);
    std::fs::create_dir_all(dir).ok()?;
    write_private(
        &path,
        &wild_entry(&parsed.display.to_string(), &name, &data),
    )?;
    Some(("XAUTHORITY".to_owned(), path.to_string_lossy().into_owned()))
}

fn write_private(path: &Path, bytes: &[u8]) -> Option<()> {
    use std::io::Write as _;
    use std::os::unix::fs::OpenOptionsExt as _;
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)
        .ok()?;
    f.write_all(bytes).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_entry_matches_any_address_of_the_display() {
        let e = wild_entry("3", b"MIT-MAGIC-COOKIE-1", &[1, 2, 3]);
        let mut want = vec![0xff, 0xff, 0, 0, 0, 1, b'3', 0, 18];
        want.extend_from_slice(b"MIT-MAGIC-COOKIE-1");
        want.extend_from_slice(&[0, 3, 1, 2, 3]);
        assert_eq!(e, want);
    }

    #[test]
    fn a_remote_display_gets_no_file() {
        let dir = anybot_store::scratch::dir("screen-tests", "xauth");
        assert_eq!(for_driver(Some("example.invalid:10"), &dir), None);
        assert!(!dir.join(FILE).exists());
    }

    #[test]
    fn the_file_is_only_for_its_owner() {
        use std::os::unix::fs::PermissionsExt as _;
        let dir = anybot_store::scratch::dir("screen-tests", "xauth-mode");
        let path = dir.join(FILE);
        write_private(&path, b"x").unwrap();
        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}
