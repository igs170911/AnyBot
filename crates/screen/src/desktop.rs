//! Choosing how this computer's screen is driven (#478): cua-driver does it
//! all on Mac and Windows; on Linux it only sees, and the desktop decides who
//! presses: wlroots Wayland (Hyprland, Sway) gets its virtual devices, X11
//! gets XTest, GNOME and KDE (portal) are reported as not supported yet.

use std::path::PathBuf;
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
use crate::{wlr, wlr_shot, x11};
#[cfg(target_os = "linux")]
use serde_json::json;

/// How this computer is pressed (when the driver cannot) and looked at quickly.
type Hands = (Option<Arc<dyn Input>>, Option<Arc<dyn Shoot>>);

/// The input and the quick look of this Linux desktop, or why there is no input.
#[cfg(target_os = "linux")]
fn platform_input() -> Result<Hands, NotReady> {
    match wlr::probe() {
        wlr::Probe::Ready(w) => {
            let shot = wlr_shot::probe().map(|s| Arc::new(s) as Arc<dyn Shoot>);
            return Ok((Some(Arc::new(*w)), shot));
        }
        wlr::Probe::Unsupported => {
            // GNOME and KDE: the RemoteDesktop portal is the way in, and it is not done yet
            return Err(NotReady::with(
                "input_unsupported",
                json!({"desktop": "portal"}),
            ));
        }
        wlr::Probe::NoWayland => {}
    }
    let x = Arc::new(x11::probe().ok_or_else(|| NotReady::new("no_desktop"))?);
    Ok((Some(x.clone()), Some(x)))
}

/// Mac and Windows: the driver presses things itself; a Mac looks with ScreenCaptureKit.
#[cfg(not(target_os = "linux"))]
fn platform_input() -> Result<Hands, NotReady> {
    #[cfg(target_os = "macos")]
    let shot = mac_shot::probe().map(|s| Arc::new(s) as Arc<dyn Shoot>);
    #[cfg(not(target_os = "macos"))]
    let shot = None;
    Ok((None, shot))
}

/// Opens the backend of this computer on the driver at a path.
pub fn opener() -> Opener {
    Arc::new(|exe: PathBuf| {
        let (input, shooter) = platform_input()?;
        let scratch = exe
            .parent()
            .map_or_else(|| PathBuf::from("shots"), |p| p.join("shots"));
        let native = Native::new(Cua::new(exe), input, scratch)
            .with_shooter(shooter)
            .checking_permissions(cfg!(target_os = "macos"));
        Ok(Arc::new(native) as Arc<dyn Backend>)
    })
}
