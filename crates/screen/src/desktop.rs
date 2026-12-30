//! Choosing how this computer's screen is driven (#478): cua-driver does it
//! all on Windows; on a Mac it sees and Quartz events press (the real pointer and keys, so
//! everything on the screen can be pressed); on Linux it only sees, and the desktop decides who
//! presses: wlroots Wayland (Hyprland, Sway) gets its virtual devices, X11
//! gets XTest, GNOME and KDE get the desktop's RemoteDesktop portal (the user
//! allows it once in the desktop's own window).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::backend::{Backend, NotReady};
use crate::cua::Cua;
use crate::input::Input;
#[cfg(target_os = "macos")]
use crate::mac_shot;
use crate::native::Native;
use crate::prepared::Opener;
use crate::shoot::Shoot;
#[cfg(target_os = "linux")]
use crate::{locate, portal, wlr, wlr_shot, x11, xauth};
#[cfg(target_os = "linux")]
use serde_json::json;

/// What was found of this computer's desktop: how to press things (when the driver cannot), how to look at
/// it quickly for the live view, and the variables the driver needs to see it.
type Found = (
    Option<Arc<dyn Input>>,
    Option<Arc<dyn Shoot>>,
    Vec<(String, String)>,
);

/// An X display found by looking: its name, its connection, the variable that gives the driver its cookie.
#[cfg(target_os = "linux")]
type Display = (String, x11::X11, Option<(String, String)>);

/// The input of this Linux desktop, or why there is none. The environment is tried first; when the program
/// did not start from the desktop (a service, ssh, an agent's shell) the sockets are looked for (#514).
/// Wayland comes before X11: a Wayland desktop has an X server too, and XTest cannot press a Wayland window.
/// An X11 desktop is also given our cookie for the driver, written in `dir`.
#[cfg(target_os = "linux")]
fn platform_input(dir: &Path) -> Result<Found, NotReady> {
    let quick = |s: Option<wlr_shot::WlrShot>| s.map(|s| Arc::new(s) as Arc<dyn Shoot>);
    // a GNOME/KDE desktop (in the environment or found by looking) may not be the one the person uses: a
    // service started by the seat's Wayland login gets its variables while the person works in a VNC or
    // xrdp X11 desktop; remember it and still try the X displays
    let mut other_portal: Option<Vec<(String, String)>> = None;
    match wlr::probe() {
        wlr::Probe::Ready(w) => {
            // the driver places a window's elements on the screen only when it can ask Hyprland where the window is, and
            // a program started from an agent's shell may not have the variable that says which Hyprland (#533)
            let env = locate::runtime_dir()
                .and_then(|d| locate::hyprland_signature(&d))
                .map(|sig| vec![("HYPRLAND_INSTANCE_SIGNATURE".to_owned(), sig)])
                .unwrap_or_default();
            return Ok((Some(Arc::new(*w)), quick(wlr_shot::probe()), env));
        }
        // GNOME and KDE: the RemoteDesktop portal is the way in, after the X desktops below
        wlr::Probe::Unsupported => other_portal = Some(Vec::new()),
        wlr::Probe::NoWayland => {}
    }
    let runtime = locate::runtime_dir();
    if let Some(dir) = &runtime {
        for name in locate::wayland_sockets(dir) {
            let env = locate::wayland_env(dir, &name);
            match wlr::probe_at(dir, &name, env.clone()) {
                wlr::Probe::Ready(w) => {
                    return Ok((
                        Some(Arc::new(*w)),
                        quick(wlr_shot::probe_at(dir, &name)),
                        env,
                    ));
                }
                wlr::Probe::Unsupported => other_portal = Some(env),
                wlr::Probe::NoWayland => {}
            }
        }
    }
    // our own session's display; a portal desktop's Xwayland would press only X windows, not that desktop
    if let Some(x) = x11::probe().filter(|x| !(other_portal.is_some() && x.is_xwayland())) {
        let x = Arc::new(x);
        let env = xauth::for_driver(None, dir).into_iter().collect();
        return Ok((Some(x.clone()), Some(x), env));
    }
    // started without a display (a background service, ssh): of the real X servers we may drive (a VNC or
    // xrdp desktop, a seat's X11 login), the one someone used last, so the desktop the Bot works on and the
    // app shows is the one the person is using; the Xwaylands of Wayland desktops are passed over
    let x_dir = Path::new(locate::X11_DIR);
    let found: Vec<Display> = locate::x_displays(x_dir)
        .into_iter()
        .filter_map(|d| {
            let f = xauth::connect(x_dir, &d, dir)?;
            x11::from_connection(f.conn, f.screen).map(|x| (d, x, f.driver_env))
        })
        .filter(|(_, x, _)| !x.is_xwayland())
        .collect();
    let idle: Vec<Option<u32>> = found.iter().map(|(_, x, _)| x.idle_ms()).collect();
    if let Some(i) = locate::most_recently_used(&idle)
        && let Some((display, x, cookie)) = found.into_iter().nth(i)
    {
        // the driver reads that desktop's elements on its accessibility bus, and what it starts joins its session
        let mut env: Vec<_> = cookie.into_iter().collect();
        if let Some(bus) = x.accessibility_bus() {
            env.push(("AT_SPI_BUS_ADDRESS".to_owned(), bus));
        }
        if let Some(bus) = locate::session_bus_of(&display) {
            env.push(("DBUS_SESSION_BUS_ADDRESS".to_owned(), bus));
        }
        let x = Arc::new(x);
        env.push(("DISPLAY".to_owned(), display));
        // the seat's Wayland the service was started with is not this desktop: the driver must not look there
        env.push(("WAYLAND_DISPLAY".to_owned(), String::new()));
        return Ok((Some(x.clone()), Some(x), env));
    }
    if let Some(env) = other_portal {
        return portal_input(dir, env);
    }
    let wayland = runtime.map_or_else(
        || "no runtime folder".to_owned(),
        |d| format!("no usable socket in {}", d.display()),
    );
    let tried = format!(
        "wayland: {wayland}; x11: no usable display in {}",
        locate::X11_DIR
    );
    Err(NotReady::with("no_desktop", json!({"tried": tried})))
}

/// The input of a GNOME or KDE desktop: a RemoteDesktop portal session; its "remember" token is kept next to
/// the driver, so the user allows once (a new driver version asks once more). The live view reads the session's own video.
#[cfg(target_os = "linux")]
fn portal_input(dir: &Path, env: Vec<(String, String)>) -> Result<Found, NotReady> {
    let session = Arc::new(portal::probe(Some(dir.join(portal::TOKEN_FILE)))?);
    Ok((Some(session.clone()), Some(session), env))
}

/// A Mac presses with its own events (the driver's presses go to one app's window and miss the Dock, the menu
/// bar, the desktop, a drag) and looks with ScreenCaptureKit; Windows: the driver does it all.
#[cfg(not(target_os = "linux"))]
fn platform_input(_dir: &Path) -> Result<Found, NotReady> {
    #[cfg(target_os = "macos")]
    let found: Found = (
        Some(Arc::new(crate::mac_input::MacInput::new())),
        mac_shot::probe().map(|s| Arc::new(s) as Arc<dyn Shoot>),
        Vec::new(),
    );
    #[cfg(not(target_os = "macos"))]
    let found: Found = (None, None, Vec::new());
    Ok(found)
}

/// The backend of this computer on the driver at a path (the same one `opener` opens; the evaluation of #514 keeps it as a `Native` to ask what was used).
pub fn native_here(exe: PathBuf) -> Result<Native, NotReady> {
    native_with(exe, Vec::new())
}

/// The same, with more variables for the programs the driver starts (the evaluation gives them a settings folder of their own).
pub fn native_with(exe: PathBuf, more: Vec<(String, String)>) -> Result<Native, NotReady> {
    let home = exe.parent().map_or_else(PathBuf::new, Path::to_path_buf);
    let (input, shooter, mut env) = platform_input(&home)?;
    env.extend(more);
    let scratch = home.join("shots");
    let native = Native::new(Cua::new(exe).with_env(env), input, scratch);
    #[cfg(target_os = "linux")]
    let native = if native.presser() == "portal" {
        native.reading_gnome()
    } else {
        native
    };
    Ok(native
        .reading_fields()
        .minding_input_method()
        .with_shooter(shooter)
        .checking_permissions(cfg!(target_os = "macos")))
}

/// Opens the backend of this computer on the driver at a path.
pub fn opener() -> Opener {
    Arc::new(|exe: PathBuf| native_here(exe).map(|n| Arc::new(n) as Arc<dyn Backend>))
}
