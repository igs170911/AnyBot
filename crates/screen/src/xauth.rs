//! The X11 cookie handed to the driver: the driver's own lookup can pick another entry of the same display
//! (an xrdp session writes a hostname entry and a local one with different cookies), so the cookie our own
//! connection uses is written once more as a wildcard entry in a file of ours, and the driver gets `XAUTHORITY`.
//! Also the quick hello to a display before connecting for real: a socket nobody serves would wait forever.

use std::io::{Read as _, Write as _};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;

use x11rb_protocol::connect::Connect;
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

/// How long a display may take to answer the hello.
const HELLO: Duration = Duration::from_secs(2);

/// Whether the X server of display `name` (`:3`) in the socket folder `dir` lets us in within [`HELLO`]: a
/// socket left for a server that is not there (GNOME keeps one for an Xwayland it starts later) never answers,
/// and the real connection has no time limit.
pub fn answers(dir: &Path, name: &str) -> bool {
    let Ok(parsed) = parse_display(Some(name)) else {
        return false;
    };
    let auth = get_auth(Family::LOCAL, &hostname(), parsed.display)
        .ok()
        .flatten()
        .unwrap_or_default();
    hello(&dir.join(format!("X{}", parsed.display)), auth).is_some()
}

/// Connects without waiting: a server that never accepts fills its queue, and a blocking connect to a full
/// queue waits forever (the read and write time limits start only once connected).
fn connect_now(socket: &Path) -> Option<UnixStream> {
    use rustix::net::{
        AddressFamily, SocketAddrUnix, SocketFlags, SocketType, connect, socket_with,
    };
    let fd = socket_with(
        AddressFamily::UNIX,
        SocketType::STREAM,
        SocketFlags::NONBLOCK | SocketFlags::CLOEXEC,
        None,
    )
    .ok()?;
    match connect(&fd, &SocketAddrUnix::new(socket).ok()?) {
        Ok(()) | Err(rustix::io::Errno::INPROGRESS) => {}
        // EAGAIN: the queue is full, nobody is taking connections
        Err(_) => return None,
    }
    let stream = UnixStream::from(fd);
    stream.set_nonblocking(false).ok()?;
    Some(stream)
}

fn hello(socket: &Path, (name, data): (Vec<u8>, Vec<u8>)) -> Option<()> {
    let mut stream = connect_now(socket)?;
    stream.set_read_timeout(Some(HELLO)).ok()?;
    stream.set_write_timeout(Some(HELLO)).ok()?;
    let (mut connect, request) = Connect::with_authorization(name, data);
    stream.write_all(&request).ok()?;
    loop {
        let n = stream.read(connect.buffer()).ok()?;
        if n == 0 {
            return None;
        }
        if connect.advance(n) {
            return connect.into_setup().ok().map(|_| ());
        }
    }
}

fn write_private(path: &Path, bytes: &[u8]) -> Option<()> {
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
    fn a_socket_nobody_serves_is_given_up_on() {
        let dir = anybot_store::scratch::dir("screen-tests", "xauth-silent");
        // listening but never accepting: what GNOME's spare X socket does
        let _silent = std::os::unix::net::UnixListener::bind(dir.join("X7")).unwrap();
        let start = std::time::Instant::now();
        assert!(!answers(&dir, ":7"));
        assert!(start.elapsed() < HELLO * 2);
    }

    #[test]
    fn a_full_queue_is_given_up_on_at_once() {
        let dir = anybot_store::scratch::dir("screen-tests", "xauth-full");
        let path = dir.join("X6");
        let silent = std::os::unix::net::UnixListener::bind(&path).unwrap();
        // fill the queue (its length depends on the system), as connections that were never accepted do
        let mut held = Vec::new();
        while let Some(s) = connect_now(&path) {
            held.push(s);
            assert!(held.len() < 10_000);
        }
        let start = std::time::Instant::now();
        assert!(!answers(&dir, ":6"));
        assert!(start.elapsed() < HELLO);
        drop(silent);
    }

    #[test]
    fn a_missing_socket_or_a_bad_name_does_not_answer() {
        let dir = anybot_store::scratch::dir("screen-tests", "xauth-missing");
        assert!(!answers(&dir, ":8"));
        assert!(!answers(&dir, "not a display"));
    }

    #[test]
    fn a_server_that_refuses_us_does_not_answer() {
        let dir = anybot_store::scratch::dir("screen-tests", "xauth-server");
        let listener = std::os::unix::net::UnixListener::bind(dir.join("X5")).unwrap();
        let server = std::thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let mut req = [0u8; 12];
            s.read_exact(&mut req).unwrap();
            // a refusal: status 0, reason length 2, protocol 11.0, 1 word of reason
            s.write_all(&[0, 2, 11, 0, 0, 0, 1, 0, b'n', b'o', 0, 0])
                .unwrap();
        });
        assert!(!answers(&dir, ":5"));
        server.join().unwrap();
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
