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
use crate::{wlr, x11};
#[cfg(target_os = "linux")]
use serde_json::json;

/// The input of this Linux desktop, or why there is none.
#[cfg(target_os = "linux")]
fn platform_input() -> Result<Option<Arc<dyn Input>>, NotReady> {
    match wlr::probe() {
        wlr::Probe::Ready(w) => return Ok(Some(Arc::new(*w))),
        wlr::Probe::Unsupported => {
            // GNOME and KDE: the RemoteDesktop portal is the way in, and it is not done yet
            return Err(NotReady::with(
                "input_unsupported",
                json!({"desktop": "portal"}),
            ));
        }
        wlr::Probe::NoWayland => {}
    }
    x11::probe()
        .map(|x| Some(Arc::new(x) as Arc<dyn Input>))
        .ok_or_else(|| NotReady::new("no_desktop"))
}

/// Mac and Windows: the driver presses things itself.
#[cfg(not(target_os = "linux"))]
fn platform_input() -> Result<Option<Arc<dyn Input>>, NotReady> {
    Ok(None)
}

/// Opens the backend of this computer on the driver at a path.
pub fn opener() -> Opener {
    Arc::new(|exe: PathBuf| {
        let input = platform_input()?;
        let scratch = exe
            .parent()
            .map_or_else(|| PathBuf::from("shots"), |p| p.join("shots"));
        let native = Native::new(Cua::new(exe), input, scratch)
            .checking_permissions(cfg!(target_os = "macos"));
        Ok(Arc::new(native) as Arc<dyn Backend>)
    })
}
