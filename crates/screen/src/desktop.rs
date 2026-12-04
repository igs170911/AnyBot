//! Choosing how this computer's screen is driven (#478): cua-driver does it
//! all on Mac and Windows; on Linux it only sees, and the desktop decides who
//! presses: wlroots Wayland (Hyprland, Sway) gets its virtual devices, X11
//! gets XTest, GNOME and KDE (portal) are reported as not supported yet.

use std::path::PathBuf;
use std::sync::Arc;

use crate::backend::{Backend, NotReady};
use crate::cua::Cua;
use crate::input::Input;
use crate::native::Native;
use crate::prepared::Opener;
#[cfg(target_os = "linux")]
use crate::{locate, wlr, x11};
#[cfg(target_os = "linux")]
use serde_json::json;

/// What was found of this computer's desktop: how to press things, and the variables the driver needs to see it.
type Found = (Option<Arc<dyn Input>>, Vec<(String, String)>);

/// The input of this Linux desktop, or why there is none. The environment is tried first; when the program
/// did not start from the desktop (a service, ssh, an agent's shell) the sockets are looked for (#514).
/// Wayland comes before X11: a Wayland desktop has an X server too, and XTest cannot press a Wayland window.
#[cfg(target_os = "linux")]
fn platform_input() -> Result<Found, NotReady> {
    let unsupported = || NotReady::with("input_unsupported", json!({"desktop": "portal"}));
    match wlr::probe() {
        wlr::Probe::Ready(w) => return Ok((Some(Arc::new(*w)), Vec::new())),
        // GNOME and KDE: the RemoteDesktop portal is the way in, and it is not done yet
        wlr::Probe::Unsupported => return Err(unsupported()),
        wlr::Probe::NoWayland => {}
    }
    let runtime = locate::runtime_dir();
    if let Some(dir) = &runtime {
        for name in locate::wayland_sockets(dir) {
            let env = locate::wayland_env(dir, &name);
            match wlr::probe_at(dir, &name, env.clone()) {
                wlr::Probe::Ready(w) => return Ok((Some(Arc::new(*w)), env)),
                wlr::Probe::Unsupported => return Err(unsupported()),
                wlr::Probe::NoWayland => {}
            }
        }
    }
    if let Some(x) = x11::probe() {
        return Ok((Some(Arc::new(x)), Vec::new()));
    }
    for display in locate::x_displays(std::path::Path::new(locate::X11_DIR)) {
        if let Some(x) = x11::probe_display(Some(&display)) {
            return Ok((Some(Arc::new(x)), vec![("DISPLAY".to_owned(), display)]));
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

/// Mac and Windows: the driver presses things itself.
#[cfg(not(target_os = "linux"))]
fn platform_input() -> Result<Found, NotReady> {
    Ok((None, Vec::new()))
}

/// The backend of this computer on the driver at a path (the same one `opener` opens; the evaluation of #514 keeps it as a `Native` to ask what was used).
pub fn native_here(exe: PathBuf) -> Result<Native, NotReady> {
    native_with(exe, Vec::new())
}

/// The same, with more variables for the programs the driver starts (the evaluation gives them a settings folder of their own).
pub fn native_with(exe: PathBuf, more: Vec<(String, String)>) -> Result<Native, NotReady> {
    let (input, mut env) = platform_input()?;
    env.extend(more);
    let scratch = exe
        .parent()
        .map_or_else(|| PathBuf::from("shots"), |p| p.join("shots"));
    Ok(Native::new(Cua::new(exe).with_env(env), input, scratch)
        .checking_permissions(cfg!(target_os = "macos")))
}

/// Opens the backend of this computer on the driver at a path.
pub fn opener() -> Opener {
    Arc::new(|exe: PathBuf| native_here(exe).map(|n| Arc::new(n) as Arc<dyn Backend>))
}
