//! The X11 cookie handed to the driver: the driver's own lookup can pick another entry of the same display
//! (an xrdp session writes a hostname entry and a local one with different cookies), so the cookie our own
//! connection uses is written once more as a wildcard entry in a file of ours, and the driver gets `XAUTHORITY`.
//! Also the quick hello to a display before connecting for real: a socket nobody serves would wait forever.
//! The cookie of a display is looked for in `XAUTHORITY` and then in `~/.Xauthority`: a service started by
//! the seat's Wayland login points `XAUTHORITY` at that Xwayland's file, while a VNC desktop keeps its cookie
//! in the home folder.

use std::io::{Read as _, Write as _};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;

use x11rb::rust_connection::{DefaultStream, RustConnection};
use x11rb_protocol::connect::Connect;
use x11rb_protocol::parse_display::parse_display;
use x11rb_protocol::xauth::{Family, get_auth};

/// The name of the file the cookie is written to.
const FILE: &str = "xauthority";
/// The family of an entry that matches every address (`FamilyWild`).
const WILD: u16 = 0xffff;

/// One `.Xauthority` entry that matches any address of display `number`.
pub(crate) fn wild_entry(number: &str, name: &[u8], data: &[u8]) -> Vec<u8> {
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
    let cookie = get_auth(Family::LOCAL, &hostname(), parsed.display).ok()??;
    write_for_driver(parsed.display, &cookie, dir)
}

/// Writes `cookie` of local display number `display` into `dir` as an entry for any address and gives the
/// variable that points the driver at it.
fn write_for_driver(display: u16, (name, data): &Cookie, dir: &Path) -> Option<(String, String)> {
    if name.is_empty() {
        return None;
    }
    let path = dir.join(FILE);
    std::fs::create_dir_all(dir).ok()?;
    write_private(&path, &wild_entry(&display.to_string(), name, data))?;
    Some(("XAUTHORITY".to_owned(), path.to_string_lossy().into_owned()))
}

/// A cookie: the name of the scheme and its data (both empty: none).
type Cookie = (Vec<u8>, Vec<u8>);

/// How long a display may take to answer the hello.
const HELLO: Duration = Duration::from_secs(2);

/// The display number of `name` (`:3`) in the socket folder `dir` and the first cookie its server lets in
/// within [`HELLO`] (a socket left for a server that is not there, as GNOME keeps one for an Xwayland it
/// starts later, never answers, and the real connection has no time limit). Each cookie that may be its own is
/// tried: a Wayland login's `XAUTHORITY` holds an entry for every display number that a VNC desktop refuses.
fn working(dir: &Path, name: &str) -> Option<(u16, Cookie)> {
    let parsed = parse_display(Some(name)).ok()?;
    let socket = dir.join(format!("X{}", parsed.display));
    for cookie in cookies(parsed.display) {
        match hello(&socket, cookie.clone()) {
            Hello::In => return Some((parsed.display, cookie)),
            Hello::Refused => {}
            // nobody answered: another cookie would wait as long again
            Hello::Silent => return None,
        }
    }
    None
}

/// The family of an entry for this computer's own displays (`FamilyLocal`).
const LOCAL: u16 = 256;

/// The cookies that may let us into local display `display`: `XAUTHORITY`'s (or `~/.Xauthority`'s when it is
/// not set), `~/.Xauthority`'s, and none at all (a server that lets anyone in).
fn cookies(display: u16) -> Vec<Cookie> {
    let from_env = get_auth(Family::LOCAL, &hostname(), display).ok().flatten();
    let from_home = std::env::home_dir()
        .and_then(|h| std::fs::read(h.join(".Xauthority")).ok())
        .and_then(|bytes| find(&bytes, &hostname(), display));
    let mut out: Vec<Cookie> = Vec::new();
    for c in [from_env, from_home, Some(Cookie::default())]
        .into_iter()
        .flatten()
    {
        if !out.contains(&c) {
            out.push(c);
        }
    }
    out
}

/// The entry of `.Xauthority` contents `bytes` for display `display` of this computer (`host`).
fn find(bytes: &[u8], host: &[u8], display: u16) -> Option<Cookie> {
    let number = display.to_string();
    let mut rest = bytes;
    while let Some(family) = take_u16(&mut rest) {
        let address = take_field(&mut rest)?;
        let num = take_field(&mut rest)?;
        let name = take_field(&mut rest)?;
        let data = take_field(&mut rest)?;
        let here = family == WILD || (family == LOCAL && address == host);
        if here && num == number.as_bytes() {
            return Some((name.to_vec(), data.to_vec()));
        }
    }
    None
}

fn take_u16(rest: &mut &[u8]) -> Option<u16> {
    let (head, tail) = rest.split_first_chunk::<2>()?;
    *rest = tail;
    Some(u16::from_be_bytes(*head))
}

fn take_field<'a>(rest: &mut &'a [u8]) -> Option<&'a [u8]> {
    let len = usize::from(take_u16(rest)?);
    let (field, tail) = rest.split_at_checked(len)?;
    *rest = tail;
    Some(field)
}

/// A display found by looking: the connection to it (with the cookie it took), the screen number to use, and
/// the variable that gives the driver that cookie (written in `driver_dir`).
pub struct Found {
    pub conn: RustConnection,
    pub screen: usize,
    pub driver_env: Option<(String, String)>,
}

/// Connects to display `name` (`:3`) in the socket folder `dir` once it answered the hello.
pub fn connect(dir: &Path, name: &str, driver_dir: &Path) -> Option<Found> {
    let (display, cookie) = working(dir, name)?;
    let screen = usize::from(parse_display(Some(name)).ok()?.screen);
    let socket = UnixStream::connect(dir.join(format!("X{display}"))).ok()?;
    let (stream, _) = DefaultStream::from_unix_stream(socket).ok()?;
    let (auth_name, auth_data) = cookie.clone();
    let conn =
        RustConnection::connect_to_stream_with_auth_info(stream, screen, auth_name, auth_data)
            .ok()?;
    let driver_env = write_for_driver(display, &cookie, driver_dir);
    Some(Found {
        conn,
        screen,
        driver_env,
    })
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

/// How a server took our hello.
enum Hello {
    In,
    Refused,
    Silent,
}

fn hello(socket: &Path, (name, data): Cookie) -> Hello {
    let Some(mut stream) = connect_now(socket) else {
        return Hello::Silent;
    };
    let ready = stream.set_read_timeout(Some(HELLO)).is_ok()
        && stream.set_write_timeout(Some(HELLO)).is_ok();
    let (mut connect, request) = Connect::with_authorization(name, data);
    if !ready || stream.write_all(&request).is_err() {
        return Hello::Silent;
    }
    loop {
        match stream.read(connect.buffer()) {
            Ok(0) => return Hello::Refused,
            Ok(n) if connect.advance(n) => {
                return if connect.into_setup().is_ok() {
                    Hello::In
                } else {
                    Hello::Refused
                };
            }
            Ok(_) => {}
            Err(_) => return Hello::Silent,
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

    fn answers(dir: &Path, name: &str) -> bool {
        working(dir, name).is_some()
    }

    #[test]
    fn the_entry_matches_any_address_of_the_display() {
        let e = wild_entry("3", b"MIT-MAGIC-COOKIE-1", &[1, 2, 3]);
        let mut want = vec![0xff, 0xff, 0, 0, 0, 1, b'3', 0, 18];
        want.extend_from_slice(b"MIT-MAGIC-COOKIE-1");
        want.extend_from_slice(&[0, 3, 1, 2, 3]);
        assert_eq!(e, want);
    }

    #[test]
    fn the_cookie_of_a_display_is_found_among_other_entries() {
        let mut file = Vec::new();
        // another computer's entry, then this computer's display 1, then a wildcard for display 3
        for (family, address, number, data) in [
            (LOCAL, &b"elsewhere"[..], "3", &[9u8][..]),
            (LOCAL, b"here", "1", &[1]),
            (WILD, b"", "3", &[3, 3]),
        ] {
            file.extend_from_slice(&family.to_be_bytes());
            for field in [address, number.as_bytes(), b"MIT-MAGIC-COOKIE-1", data] {
                file.extend_from_slice(&u16::try_from(field.len()).unwrap().to_be_bytes());
                file.extend_from_slice(field);
            }
        }
        let cookie = |d| find(&file, b"here", d).map(|(_, data)| data);
        assert_eq!(cookie(1), Some(vec![1]));
        assert_eq!(cookie(3), Some(vec![3, 3]));
        assert_eq!(cookie(2), None);
        // a cut-off file gives up instead of reading past its end
        assert_eq!(find(&file[..file.len() - 1], b"here", 3), None);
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

    /// The answer of an X server that lets anyone in: one screen, nothing else.
    fn welcome() -> Vec<u8> {
        use x11rb_protocol::protocol::xproto::{Screen, Setup};
        use x11rb_protocol::x11_utils::Serialize as _;
        let mut setup = Setup {
            status: 1,
            protocol_major_version: 11,
            resource_id_base: 0x0020_0000,
            resource_id_mask: 0x001f_ffff,
            maximum_request_length: u16::MAX,
            roots: vec![Screen::default()],
            ..Setup::default()
        };
        let words = (setup.serialize().len() - 8) / 4;
        setup.length = u16::try_from(words).unwrap();
        setup.serialize()
    }

    /// Serves `times` connections on `listener` as an X server that lets anyone in, and keeps them open.
    fn serve(
        listener: std::os::unix::net::UnixListener,
        times: usize,
    ) -> std::thread::JoinHandle<Vec<UnixStream>> {
        std::thread::spawn(move || {
            (0..times)
                .map(|_| {
                    let (mut s, _) = listener.accept().unwrap();
                    let mut req = [0u8; 12];
                    s.read_exact(&mut req).unwrap();
                    s.write_all(&welcome()).unwrap();
                    s
                })
                .collect()
        })
    }

    #[test]
    fn a_display_that_answers_is_connected_to_on_the_screen_named() {
        let dir = anybot_store::scratch::dir("screen-tests", "xauth-connect");
        // a number no real display has, so no cookie of the person's is found for it
        let listener = std::os::unix::net::UnixListener::bind(dir.join("X4711")).unwrap();
        // the hello, then the connection that is kept
        let server = serve(listener, 2);
        let found = connect(&dir, ":4711.0", &dir.join("driver"));
        let held = server.join().unwrap();
        let found = found.expect("connected");
        assert_eq!(found.screen, 0);
        assert_eq!(held.len(), 2);
        // the cookie that got in is the one the driver is given; without one there is no file
        let written = dir.join("driver").join(FILE).exists();
        assert_eq!(found.driver_env.is_some(), written);
        // a screen the display does not have is not connected to
        let listener = std::os::unix::net::UnixListener::bind(dir.join("X4712")).unwrap();
        let server = serve(listener, 2);
        assert!(connect(&dir, ":4712.3", &dir.join("driver")).is_none());
        assert_eq!(server.join().unwrap().len(), 2);
        // and nothing is connected to where nobody listens
        assert!(connect(&dir, ":4713", &dir.join("driver")).is_none());
    }

    #[test]
    fn the_drivers_file_holds_the_cookie_for_any_address_of_the_display() {
        let dir = anybot_store::scratch::dir("screen-tests", "xauth-driver");
        let to = dir.join("deep").join("driver");
        let cookie: Cookie = (b"MIT-MAGIC-COOKIE-1".to_vec(), vec![7, 8, 9]);
        let env = write_for_driver(12, &cookie, &to);
        let path = to.join(FILE);
        assert_eq!(
            env,
            Some(("XAUTHORITY".to_owned(), path.to_string_lossy().into_owned()))
        );
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(bytes, wild_entry("12", &cookie.0, &cookie.1));
        // the driver reads it back as the cookie of display 12, whatever this computer is called
        assert_eq!(find(&bytes, b"any-host", 12), Some(cookie));
        // a display that needs no cookie gets no file
        let none = dir.join("none");
        assert_eq!(write_for_driver(12, &Cookie::default(), &none), None);
        assert!(!none.exists());
    }

    #[test]
    fn a_local_display_gets_a_file_only_when_it_has_a_cookie() {
        let dir = anybot_store::scratch::dir("screen-tests", "xauth-local");
        let env = for_driver(Some(":4714"), &dir);
        assert_eq!(env.is_some(), dir.join(FILE).exists());
        if let Some((name, path)) = env {
            assert_eq!(name, "XAUTHORITY");
            assert_eq!(Path::new(&path), dir.join(FILE));
        }
    }
}
