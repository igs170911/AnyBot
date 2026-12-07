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
use crate::{locate, portal, wlr, wlr_shot, x11};
#[cfg(target_os = "linux")]
use serde_json::json;

/// What was found of this computer's desktop: how to press things (when the driver cannot), how to look at
/// it quickly for the live view, and the variables the driver needs to see it.
type Found = (
    Option<Arc<dyn Input>>,
    Option<Arc<dyn Shoot>>,
    Vec<(String, String)>,
);

/// The input of this Linux desktop, or why there is none. The environment is tried first; when the program
/// did not start from the desktop (a service, ssh, an agent's shell) the sockets are looked for (#514).
/// Wayland comes before X11: a Wayland desktop has an X server too, and XTest cannot press a Wayland window.
#[cfg(target_os = "linux")]
fn platform_input(exe: &Path) -> Result<Found, NotReady> {
    let quick = |s: Option<wlr_shot::WlrShot>| s.map(|s| Arc::new(s) as Arc<dyn Shoot>);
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
        // GNOME and KDE: the RemoteDesktop portal is the way in
        wlr::Probe::Unsupported => return portal_input(exe, Vec::new()),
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
                wlr::Probe::Unsupported => return portal_input(exe, env),
                wlr::Probe::NoWayland => {}
            }
        }
    }
    if let Some(x) = x11::probe() {
        let x = Arc::new(x);
        return Ok((Some(x.clone()), Some(x), Vec::new()));
    }
    for display in locate::x_displays(std::path::Path::new(locate::X11_DIR)) {
        if let Some(x) = x11::probe_display(Some(&display)) {
            let x = Arc::new(x);
            return Ok((
                Some(x.clone()),
                Some(x),
                vec![("DISPLAY".to_owned(), display)],
            ));
        }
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
/// the driver, so the user allows once (a new driver version asks once more). No quick look for the live view.
#[cfg(target_os = "linux")]
fn portal_input(exe: &Path, env: Vec<(String, String)>) -> Result<Found, NotReady> {
    let token = exe.parent().map(|d| d.join(portal::TOKEN_FILE));
    let input = portal::probe(token)?;
    Ok((Some(Arc::new(input)), None, env))
}

/// A Mac presses with its own events (the driver's presses go to one app's window and miss the Dock, the menu
/// bar, the desktop, a drag) and looks with ScreenCaptureKit; Windows: the driver does it all.
#[cfg(not(target_os = "linux"))]
fn platform_input(_exe: &Path) -> Result<Found, NotReady> {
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
    let (input, shooter, mut env) = platform_input(&exe)?;
    env.extend(more);
    let scratch = exe
        .parent()
        .map_or_else(|| PathBuf::from("shots"), |p| p.join("shots"));
    Ok(Native::new(Cua::new(exe).with_env(env), input, scratch)
        .with_shooter(shooter)
        .checking_permissions(cfg!(target_os = "macos")))
}

/// Opens the backend of this computer on the driver at a path.
pub fn opener() -> Opener {
    Arc::new(|exe: PathBuf| native_here(exe).map(|n| Arc::new(n) as Arc<dyn Backend>))
}
