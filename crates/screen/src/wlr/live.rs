//! The wheel of a wlroots desktop, by notches or by pixels, and the keys the person's hand in the live view keeps down.

use wayland_client::protocol::wl_pointer::{Axis, AxisSource};

use super::{ENTER, STEP, TAB, Wlr, failed, lock};
use crate::backend::Result;
use crate::input::{NOTCH, Turn};
use crate::keys::mod_of_keysym;

/// What a notch of a wheel is on the wire.
const WIRE_NOTCH: f64 = 10.0;

impl Wlr {
    /// Turn the wheel by notches at a point the pointer may not be at yet.
    pub(super) fn scroll_axis(&self, at: (i32, i32), axis: Axis, lines: i32) -> Result<()> {
        let screen = self.screen();
        let mut s = lock(&self.session);
        // the window under the pointer has to be told the pointer is there before a wheel turn means anything to it
        s.move_to((at.0 - 2, at.1), screen);
        std::thread::sleep(STEP);
        s.move_to(at, screen);
        s.flush()?;
        std::thread::sleep(ENTER);
        s.pointer.axis_source(AxisSource::Wheel);
        s.pointer
            .axis_discrete(s.now(), axis, f64::from(lines) * WIRE_NOTCH, lines);
        s.pointer.frame();
        s.flush()
    }

    /// Turn the wheel at a point: no rest before it, as the person's pointer is already there.
    pub(super) fn turn(&self, at: (i32, i32), turn: Turn) -> Result<()> {
        let screen = self.screen();
        let mut s = lock(&self.session);
        s.move_to(at, screen);
        let source = if turn.fine {
            AxisSource::Finger
        } else {
            AxisSource::Wheel
        };
        s.pointer.axis_source(source);
        for (axis, by) in [
            (Axis::VerticalScroll, turn.dy),
            (Axis::HorizontalScroll, turn.dx),
        ] {
            let lines = by / NOTCH;
            if turn.fine && by != 0 {
                s.pointer.axis(s.now(), axis, f64::from(by));
            } else if lines != 0 {
                let far = f64::from(lines) * WIRE_NOTCH;
                s.pointer.axis_discrete(s.now(), axis, far, lines);
            }
        }
        s.pointer.frame();
        s.flush()
    }

    /// Every key of the layout that makes no character, but Tab: with Alt it asks the compositor for the next window.
    pub(super) fn can_hold(&self, keysym: u32) -> bool {
        mod_of_keysym(keysym) != 0
            || (keysym > 0xff00 && keysym != TAB && lock(&self.session).codes.contains_key(&keysym))
    }

    pub(super) fn hold_key(&self, keysym: u32, down: bool) -> Result<()> {
        let mut s = lock(&self.session);
        let modifier = mod_of_keysym(keysym);
        if modifier != 0 {
            s.held = if down {
                s.held | modifier
            } else {
                s.held & !modifier
            };
            s.shared.modifiers(s.held, 0, 0, 0);
        } else {
            let code = s.codes.get(&keysym).copied();
            let code = code.ok_or_else(|| failed("no such key"))?;
            s.shared.key(s.now(), code, u32::from(down));
        }
        s.flush()
    }
}
