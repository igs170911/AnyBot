//! What puts the pointer and keys on a desktop as the real mouse and keyboard would (Linux: cua-driver's own
//! input is refused without a compositor plugin; a Mac: the driver's presses go into one app only).

use crate::backend::{App, Error, Result};

/// A mouse button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Left,
    Middle,
    Right,
}

impl Button {
    /// The button a page or a tool names (`middle`, `right`; anything else is the left one).
    pub fn named(name: Option<&str>) -> Self {
        match name {
            Some("middle") => Self::Middle,
            Some("right") => Self::Right,
            _ => Self::Left,
        }
    }
}

/// What a notch of a wheel is in a [`Turn`].
pub const NOTCH: i32 = 100;

/// A turn of the person's wheel, in pixels to the right and down; `fine` when it comes from a touchpad, which goes
/// by pixels and not by notches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Turn {
    pub dx: i32,
    pub dy: i32,
    pub fine: bool,
}

/// A notch in the units of a Wayland pointer: programs scroll `10` of them as far as one notch, a touchpad's too.
pub const WIRE_NOTCH: f64 = 10.0;

impl Turn {
    /// The turn in the units of a Wayland pointer, to the right and down.
    pub fn on_the_wire(self) -> (f64, f64) {
        let units = |by: i32| f64::from(by) / f64::from(NOTCH) * WIRE_NOTCH;
        (units(self.dx), units(self.dy))
    }
}

/// The desktop's clipboard, where our own input reaches it and the driver does not.
pub trait Clipboard: Send + Sync {
    /// The text on it, if there is any.
    fn read(&self) -> Result<Option<String>>;
    /// Put `text` on it.
    fn write(&self, text: &str) -> Result<()>;
    /// How often our text has been taken from it so far; `None` where the desktop does not tell.
    fn taken(&self) -> Option<u64> {
        None
    }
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
    /// Whether every character of `text` can be typed; what cannot is pasted.
    fn has_keys_for(&self, _text: &str) -> bool {
        true
    }
    /// The clipboard of this desktop when it comes with the input; `None`: the driver has it.
    fn clipboard(&self) -> Option<&dyn Clipboard> {
        None
    }
    /// See [`crate::Backend::ask_anew`].
    fn ask_anew(&self) {}
    /// Press one key with modifiers held.
    fn key(&self, mods: u32, keysym: u32) -> Result<()>;
    /// Turn the wheel at a point; negative lines is up.
    fn scroll(&self, at: (i32, i32), lines: i32) -> Result<()>;
    /// Turn the horizontal wheel at a point; negative lines is left, positive is right.
    fn scroll_horizontal(&self, at: (i32, i32), lines: i32) -> Result<()> {
        let _ = (at, lines);
        Ok(())
    }
    /// Turn the wheel at a point as the person does in the live view: at once, as far as `turn` says. `mods` are the
    /// modifier keys of a desktop that does not hold them ([`Input::holds`]).
    fn wheel(&self, at: (i32, i32), turn: Turn, mods: u32) -> Result<()> {
        let _ = mods;
        if turn.dy / NOTCH != 0 {
            self.scroll(at, turn.dy / NOTCH)?;
        }
        if turn.dx / NOTCH != 0 {
            self.scroll_horizontal(at, turn.dx / NOTCH)?;
        }
        Ok(())
    }
    /// Whether [`Input::hold`] can hold this key down.
    fn holds(&self, _keysym: u32) -> bool {
        false
    }
    /// A key goes down and stays down (the desktop repeats it), or comes up.
    fn hold(&self, keysym: u32, _down: bool) -> Result<()> {
        Err(Error::Failed(format!("cannot hold keysym {keysym:#x}")))
    }
    /// Put the pointer at a point; with `press`, a button goes down (`true`) or comes up there (`false`) while
    /// the modifier keys `mods` are held. A button held across calls is a drag.
    fn pointer(&self, at: (i32, i32), press: Option<(Button, bool)>, mods: u32) -> Result<()>;
    /// Press at `from`, move to `to`, let go.
    fn drag(&self, from: (i32, i32), to: (i32, i32)) -> Result<()>;
    /// Ask the desktop to close a window as its × does; `false` when it cannot be asked.
    fn close_window(&self, _id: i64) -> bool {
        false
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_button_nobody_knows_is_the_left_one() {
        let of = |name| Button::named(Some(name));
        assert_eq!(
            [of("middle"), of("right"), of("left"), of("nonsense")],
            [Button::Middle, Button::Right, Button::Left, Button::Left]
        );
        assert_eq!(Button::named(None), Button::Left);
    }

    // FR-scr-15: measured in Chromium on Sway, where 10 units scroll 120 pixels whatever the pointer says it is
    #[test]
    fn a_touchpad_goes_as_far_as_a_wheel_that_turned_as_much() {
        let turn = |dx, dy, fine| Turn { dx, dy, fine }.on_the_wire();
        assert_eq!(turn(0, NOTCH, false), (0.0, WIRE_NOTCH));
        assert_eq!(turn(-50, 200, true), (-5.0, 20.0));
    }
}
