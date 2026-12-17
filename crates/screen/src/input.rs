//! What puts the pointer and keys on a desktop as the real mouse and keyboard would (Linux: cua-driver's own
//! input is refused without a compositor plugin; a Mac: the driver's presses go into one app only).

use crate::backend::{App, Result};

/// A mouse button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Left,
    Right,
}

/// One way of driving a desktop: the Wayland virtual devices, XTest or Quartz events.
/// Everything is in the screen's own pixels and blocks until sent.
pub trait Input: Send + Sync {
    /// Which way this is (`wlr`, `x11`, `quartz`), for the status and the logs.
    fn name(&self) -> &'static str;
    /// The screen's size, so absolute positions can be sent (told before the first action).
    fn set_screen(&self, w: i32, h: i32);
    /// Press `button` `count` times at a point, holding the modifier keys.
    fn click(&self, at: (i32, i32), button: Button, count: u8, mods: u32) -> Result<()>;
    /// Type text.
    fn type_text(&self, text: &str) -> Result<()>;
    /// Press one key with modifiers held.
    fn key(&self, mods: u32, keysym: u32) -> Result<()>;
    /// Turn the wheel at a point; negative lines is up.
    fn scroll(&self, at: (i32, i32), lines: i32) -> Result<()>;
    /// Turn the horizontal wheel at a point; negative lines is left, positive is right.
    fn scroll_horizontal(&self, at: (i32, i32), lines: i32) -> Result<()> {
        let _ = (at, lines);
        Ok(())
    }
    /// Put the pointer at a point; with `press`, a button goes down (`true`) or comes up there (`false`) while
    /// the modifier keys `mods` are held. A button held across calls is a drag.
    fn pointer(&self, at: (i32, i32), press: Option<(Button, bool)>, mods: u32) -> Result<()>;
    /// Press at `from`, move to `to`, let go.
    fn drag(&self, from: (i32, i32), to: (i32, i32)) -> Result<()>;
    /// When a person last used this desktop's mouse or keyboard, when this desktop can tell it from the Bot's own input
    /// (INV-screen-6); `None`: it cannot, and the person is not seen.
    fn user_activity(&self) -> Option<std::sync::Arc<crate::user::Activity>> {
        None
    }
    /// Where the pointer is now, when this desktop can tell (to see the user moving it).
    fn cursor(&self) -> Option<(i32, i32)>;
    /// The program in front, when this desktop can tell.
    fn front(&self) -> Option<App>;
    /// The process of the window in front, when this desktop can tell.
    fn front_pid(&self) -> Option<u32> {
        None
    }
    /// Client-side decoration frame extents `(left, top)` of an X11 window (`_GTK_FRAME_EXTENTS`),
    /// used to correct Chromium's double-applied X11 web-content accessibility offset.
    fn gtk_frame_extents(&self, _window_id: i64) -> Option<(i32, i32)> {
        None
    }
}
