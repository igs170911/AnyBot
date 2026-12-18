//! A desktop of a Bot's own on Linux: an Xvfb display (with a session bus of its own, and openbox when this
//! computer has it) under the same user, so the files are the person's and the operation is apart from theirs.
//! The driver and the programs it opens there get variables that point them at that display and keep them off
//! the person's Wayland and session bus; closing it ends everything that runs on that display.

use std::io::{BufRead as _, BufReader};
use std::os::unix::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use rustix::process::{Pid, Signal, kill_process, kill_process_group};
use x11rb::rust_connection::{DefaultStream, RustConnection};

use crate::backend::{Backend, NotReady};
use crate::cua::Cua;
use crate::desks::{Desk, DeskOpener};
use crate::native::Native;
use crate::provision::Provision;
use crate::shoot::Shoot;
use crate::x11::{self, X11};

/// The size of an own desktop: the live view's usual shape, small enough to read.
pub const SIZE: &str = "1440x900x24";
const WIDE: i32 = 1440;
const HIGH: i32 = 900;
/// The display numbers tried, above those people and remote desktops use.
const FIRST: u16 = 90;
const LAST: u16 = 189;
/// How long Xvfb may take to open its socket.
const START: Duration = Duration::from_secs(5);
/// The cookie's kind.
const COOKIE: &[u8] = b"MIT-MAGIC-COOKIE-1";
/// Monotonic counter so each own desktop (and each retry attempt) gets its own scratch folder.
static DESK_SEQ: AtomicU64 = AtomicU64::new(1);

/// The isolated folder under `base` for one Xvfb instance on display `display` with unique `tag`.
pub(crate) fn desk_dir(base: &Path, display: u16, tag: u64) -> PathBuf {
    base.join(format!("desk-{display}-{tag}"))
}

/// The first display number from `from` with neither a socket in `x11` nor a lock file in `tmp`.
pub(crate) fn free_display(x11: &Path, tmp: &Path, from: u16) -> Option<u16> {
    (from.max(FIRST)..=LAST)
        .find(|n| !x11.join(format!("X{n}")).exists() && !tmp.join(format!(".X{n}-lock")).exists())
}

/// The variables of the driver and of every program it opens on `display`: that display with its cookie and its
/// own session bus (so a program that runs once per session opens here instead of handing over to the person's
/// copy), and no Wayland: GTK and Qt would otherwise go to the person's `wayland-0` even without `WAYLAND_DISPLAY`.
/// An empty value takes a variable away.
pub(crate) fn desk_env(display: &str, xauth: &Path, bus: &str) -> Vec<(String, String)> {
    [
        ("DISPLAY", display),
        ("XAUTHORITY", &xauth.display().to_string()),
        ("DBUS_SESSION_BUS_ADDRESS", bus),
        ("WAYLAND_DISPLAY", ""),
        ("AT_SPI_BUS_ADDRESS", ""),
        ("HYPRLAND_INSTANCE_SIGNATURE", ""),
        ("XDG_SESSION_TYPE", "x11"),
        ("GDK_BACKEND", "x11"),
        ("QT_QPA_PLATFORM", "xcb"),
        // no GPU behind a virtual display: GTK 4's GL renderer takes seconds per window there
        ("GSK_RENDERER", "cairo"),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v.to_owned()))
    .collect()
}

/// Whether a process environment (`NAME=value`, NUL between them) is on X display `display`.
pub(crate) fn on_display(environ: &[u8], display: &str) -> bool {
    let want = format!("DISPLAY={display}");
    environ.split(|b| *b == 0).any(|v| v == want.as_bytes())
}

/// This user's processes that run on `display`, but not this one.
fn pids_on(display: &str) -> Vec<i32> {
    let me = std::process::id();
    std::fs::read_dir("/proc")
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().to_str()?.parse::<u32>().ok())
        .filter(|pid| *pid != me)
        .filter(|pid| {
            std::fs::read(format!("/proc/{pid}/environ")).is_ok_and(|env| on_display(&env, display))
        })
        .filter_map(|pid| i32::try_from(pid).ok())
        .collect()
}

fn signal(pids: &[i32], group: Option<i32>, sig: Signal) {
    for pid in pids.iter().filter_map(|p| Pid::from_raw(*p)) {
        let _ = kill_process(pid, sig);
    }
    if let Some(g) = group.and_then(Pid::from_raw) {
        let _ = kill_process_group(g, sig);
    }
}

/// The processes of one own desktop; dropping it ends them (and every program on the display) and removes its folder.
struct Procs {
    display: String,
    group: Option<i32>,
    children: Vec<Child>,
    dir: PathBuf,
}

impl Drop for Procs {
    fn drop(&mut self) {
        let (display, group) = (self.display.clone(), self.group);
        signal(&pids_on(&display), group, Signal::TERM);
        let mut children = std::mem::take(&mut self.children);
        let dir = self.dir.clone();
        // what does not end politely is killed a moment later, without holding up whoever dropped it
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(1500));
            signal(&pids_on(&display), group, Signal::KILL);
            for c in &mut children {
                let _ = c.kill();
                let _ = c.wait();
            }
            let _ = std::fs::remove_dir_all(dir);
        });
    }
}

/// A cookie nobody can guess.
fn cookie() -> Result<Vec<u8>, String> {
    let mut buf = [0u8; 16];
    let mut f = std::fs::File::open("/dev/urandom").map_err(|e| e.to_string())?;
    std::io::Read::read_exact(&mut f, &mut buf).map_err(|e| e.to_string())?;
    Ok(buf.to_vec())
}

/// Connect to display `n` once its socket answers, with `cookie`.
fn connect(n: u16, cookie: &[u8], xvfb: &mut Child) -> Result<X11, String> {
    let socket = Path::new(crate::locate::X11_DIR).join(format!("X{n}"));
    let end = Instant::now() + START;
    while Instant::now() < end {
        if let Ok(Some(status)) = xvfb.try_wait() {
            return Err(format!("Xvfb :{n} ended ({status})"));
        }
        if let Ok(s) = std::os::unix::net::UnixStream::connect(&socket)
            && let Ok((stream, _)) = DefaultStream::from_unix_stream(s)
            && let Ok(conn) = RustConnection::connect_to_stream_with_auth_info(
                stream,
                0,
                COOKIE.to_vec(),
                cookie.to_vec(),
            )
        {
            return x11::from_connection(conn, 0).ok_or_else(|| "no XTest".to_owned());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Err(format!("Xvfb :{n} did not open its socket"))
}

/// The address of a session bus started for display `env`, which runs until its group is ended.
fn session_bus(env: &[(String, String)], group: i32, procs: &mut Procs) -> Result<String, String> {
    let n = procs.display.trim_start_matches(':');
    let conf = bus::prepare(
        &procs.dir.join(format!("bus{n}")),
        &format!("anybot-desk{n}-{}", std::process::id()),
    )
    .map_err(|e| format!("dbus-daemon config: {e}"))?;
    let mut bus = Command::new("dbus-daemon")
        .arg(format!("--config-file={}", conf.display()))
        .args(["--nofork", "--print-address=1"])
        .envs(
            env.iter()
                .filter(|(_, v)| !v.is_empty())
                .map(|(k, v)| (k, v)),
        )
        .env_remove("WAYLAND_DISPLAY")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .process_group(group)
        .spawn()
        .map_err(|e| format!("dbus-daemon: {e}"))?;
    let out = bus.stdout.take();
    procs.children.push(bus);
    let mut line = String::new();
    BufReader::new(out.ok_or("dbus-daemon: no output")?)
        .read_line(&mut line)
        .map_err(|e| format!("dbus-daemon: {e}"))?;
    let addr = line.trim().to_owned();
    if addr.is_empty() {
        return Err("dbus-daemon gave no address".to_owned());
    }
    Ok(addr)
}

/// What [`start`] made: the processes, the display's name, its connection and the variables for the driver.
type Started = (Procs, String, X11, Vec<(String, String)>);

/// Start an own desktop: Xvfb on the first free display (another one when that number was taken meanwhile), its
/// session bus and the window manager when there is one, in one process group (`watchdog` ends it when AnyBot dies).
fn start(
    xvfb: &Path,
    wm: Option<&Path>,
    dir: &Path,
    watchdog: Option<&Path>,
) -> Result<Started, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let x11_dir = Path::new(crate::locate::X11_DIR);
    let mut from = FIRST;
    let cookie = cookie()?;
    for _ in 0..3 {
        let n = free_display(x11_dir, Path::new("/tmp"), from).ok_or("no free display number")?;
        from = n + 1;
        let own_dir = desk_dir(dir, n, DESK_SEQ.fetch_add(1, Ordering::Relaxed));
        std::fs::create_dir_all(&own_dir).map_err(|e| e.to_string())?;
        let auth = own_dir.join(format!("xauthority-{n}"));
        std::fs::write(
            &auth,
            crate::xauth::wild_entry(&n.to_string(), COOKIE, &cookie),
        )
        .map_err(|e| e.to_string())?;
        let mut child = Command::new(xvfb)
            .args([
                &format!(":{n}"),
                "-screen",
                "0",
                SIZE,
                "-nolisten",
                "tcp",
                "-auth",
            ])
            .arg(&auth)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .process_group(0)
            .spawn()
            .map_err(|e| format!("Xvfb: {e}"))?;
        let group = i32::try_from(child.id()).ok();
        let x = connect(n, &cookie, &mut child);
        let display = format!(":{n}");
        let mut procs = Procs {
            display: display.clone(),
            group,
            children: vec![child],
            dir: own_dir,
        };
        let Ok(x) = x else { continue };
        let group = group.unwrap_or(0);
        if let Some(program) = watchdog {
            anybot_tools::watchdog::start(program, group);
        }
        let bus = session_bus(&desk_env(&display, &auth, ""), group, &mut procs)?;
        let env = desk_env(&display, &auth, &bus);
        if let Some(wm) = wm
            && let Ok(c) = Command::new(wm)
                .envs(
                    env.iter()
                        .filter(|(_, v)| !v.is_empty())
                        .map(|(k, v)| (k, v)),
                )
                .env_remove("WAYLAND_DISPLAY")
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .process_group(group)
                .spawn()
        {
            procs.children.push(c);
        }
        return Ok((procs, display, x, env));
    }
    Err("Xvfb did not start".to_owned())
}

/// Opens own desktops with the driver of `provision`, their files under `dir`; `None` when this computer has no
/// Xvfb (the need `own_desktop`), and the Bot then waits in line instead.
pub fn opener(provision: Provision, dir: PathBuf, watchdog: Option<PathBuf>) -> Option<DeskOpener> {
    let probe = anybot_tools::needs::Probe::here(true);
    let xvfb = anybot_tools::needs::find_program("own_desktop", &probe)?;
    let wm = anybot_tools::needs::find_desk_wm(&probe);
    let open: DeskOpener = Arc::new(move || {
        let (provision, xvfb, wm, dir, watchdog) = (
            provision.clone(),
            xvfb.clone(),
            wm.clone(),
            dir.clone(),
            watchdog.clone(),
        );
        Box::pin(async move {
            let exe = provision.ensure().await?;
            let made = tokio::task::spawn_blocking(move || {
                start(&xvfb, wm.as_deref(), &dir, watchdog.as_deref())
            })
            .await
            .map_err(|e| e.to_string())
            .and_then(|r| r);
            let (procs, name, x, env) = made.map_err(|why| {
                NotReady::with("own_desktop_failed", serde_json::json!({ "why": why }))
            })?;
            let x = Arc::new(x);
            let scratch = procs.dir.join(format!("shots{name}"));
            let native = Native::new(Cua::new(exe).with_env(env), Some(x.clone()), scratch)
                .reading_fields()
                .with_shooter(Some(x as Arc<dyn Shoot>))
                .sized(WIDE, HIGH);
            Ok(Desk {
                backend: Arc::new(native) as Arc<dyn Backend>,
                name,
                keep: Box::new(procs),
            })
        })
    });
    Some(open)
}

mod bus;
#[cfg(test)]
mod tests;
