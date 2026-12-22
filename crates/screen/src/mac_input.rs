//! A Mac's own pointer and keys (Quartz events into the system's event stream): what the person does in
//! the live view and what the Bot does land exactly where they point, as if from the real mouse and
//! keyboard: the Dock, the menu bar, the desktop, a window behind another, a drag, a hover.

use std::sync::Mutex;
use std::time::Duration;

use core_graphics::display::CGDisplay;
use core_graphics::event::{
    CGEvent, CGEventFlags, CGEventTapLocation, CGEventType, CGMouseButton, EventField,
    ScrollEventUnit,
};
use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};
use core_graphics::geometry::CGPoint;

use crate::backend::{App, Error, Result};
use crate::input::{Button, Input, Turn};
use crate::keys::{ALT, CTRL, SHIFT, SUPER};
use crate::mac_keys;

/// The modifier keys.
const CMD_KEY: u16 = 0x37;
const SHIFT_KEY: u16 = 0x38;
const OPTION_KEY: u16 = 0x3A;
const CTRL_KEY: u16 = 0x3B;

/// Steps of a drag, so the program sees the pointer travel (a jump is not a drag for many).
const DRAG_STEPS: i32 = 12;
/// At most this many UTF-16 units go in one typed event (macOS cuts longer ones).
const TYPE_CHUNK: usize = 16;

pub struct MacInput {
    /// The screen's size in the pixels the pictures have (the points of the events are smaller on a Retina screen).
    screen: Mutex<Option<(i32, i32)>>,
    /// The button held down by a press without its release yet (a drag in the live view).
    held: Mutex<Option<Button>>,
}

fn source() -> Result<CGEventSource> {
    CGEventSource::new(CGEventSourceStateID::HIDSystemState)
        .map_err(|()| Error::Failed("macOS gave no event source".to_owned()))
}

fn failed(what: &str) -> Error {
    Error::Failed(format!("macOS could not make the {what} event"))
}

/// The flags of the modifier bits.
fn flags(mods: u32) -> CGEventFlags {
    let mut f = CGEventFlags::CGEventFlagNull;
    for (bit, flag) in [
        (SHIFT, CGEventFlags::CGEventFlagShift),
        (CTRL, CGEventFlags::CGEventFlagControl),
        (ALT, CGEventFlags::CGEventFlagAlternate),
        (SUPER, CGEventFlags::CGEventFlagCommand),
    ] {
        if mods & bit != 0 {
            f |= flag;
        }
    }
    f
}

/// The keys of the modifier bits, in the order they go down.
fn modifier_keys(mods: u32) -> Vec<u16> {
    [
        (SUPER, CMD_KEY),
        (CTRL, CTRL_KEY),
        (ALT, OPTION_KEY),
        (SHIFT, SHIFT_KEY),
    ]
    .into_iter()
    .filter(|(bit, _)| mods & bit != 0)
    .map(|(_, k)| k)
    .collect()
}

fn mouse_types(button: Button) -> (CGEventType, CGEventType, CGEventType, CGMouseButton) {
    match button {
        Button::Middle => (
            CGEventType::OtherMouseDown,
            CGEventType::OtherMouseUp,
            CGEventType::OtherMouseDragged,
            CGMouseButton::Center,
        ),
        Button::Left => (
            CGEventType::LeftMouseDown,
            CGEventType::LeftMouseUp,
            CGEventType::LeftMouseDragged,
            CGMouseButton::Left,
        ),
        Button::Right => (
            CGEventType::RightMouseDown,
            CGEventType::RightMouseUp,
            CGEventType::RightMouseDragged,
            CGMouseButton::Right,
        ),
    }
}

impl MacInput {
    pub fn new() -> Self {
        Self {
            screen: Mutex::new(None),
            held: Mutex::new(None),
        }
    }

    /// Picture pixels per event point (2 on a Retina screen).
    fn scale(&self) -> f64 {
        let points = CGDisplay::main().bounds().size.width;
        let pixels = crate::native::lock(&self.screen).map_or_else(
            || CGDisplay::main().pixels_wide() as f64,
            |(w, _)| f64::from(w),
        );
        if points > 0.0 && pixels > 0.0 {
            pixels / points
        } else {
            1.0
        }
    }

    fn point(&self, at: (i32, i32)) -> CGPoint {
        let s = self.scale();
        CGPoint::new(f64::from(at.0) / s, f64::from(at.1) / s)
    }

    fn mouse(
        &self,
        kind: CGEventType,
        at: CGPoint,
        button: CGMouseButton,
        mods: u32,
        clicks: i64,
    ) -> Result<()> {
        let e =
            CGEvent::new_mouse_event(source()?, kind, at, button).map_err(|()| failed("mouse"))?;
        e.set_flags(flags(mods));
        if clicks > 0 {
            e.set_integer_value_field(EventField::MOUSE_EVENT_CLICK_STATE, clicks);
        }
        e.post(CGEventTapLocation::HID);
        Ok(())
    }

    fn key_event(&self, code: u16, down: bool, mods: u32) -> Result<()> {
        let e = CGEvent::new_keyboard_event(source()?, code, down).map_err(|()| failed("key"))?;
        e.set_flags(flags(mods));
        e.post(CGEventTapLocation::HID);
        Ok(())
    }

    /// Press one key, with the modifier keys going down before it and up after it.
    fn tap(&self, code: u16, mods: u32) -> Result<()> {
        let held = modifier_keys(mods);
        let mut on = 0;
        for (k, bit) in held.iter().zip(mod_bits(mods)) {
            on |= bit;
            self.key_event(*k, true, on)?;
        }
        self.key_event(code, true, mods)?;
        self.key_event(code, false, mods)?;
        for (k, bit) in held.iter().rev().zip(mod_bits(mods).into_iter().rev()) {
            on &= !bit;
            self.key_event(*k, false, on)?;
        }
        Ok(())
    }

    /// Text that has no key of its own (Chinese, emoji, an accented letter): one event carries it.
    fn unicode(&self, text: &str) -> Result<()> {
        let units: Vec<u16> = text.encode_utf16().collect();
        for chunk in units.chunks(TYPE_CHUNK) {
            let s = String::from_utf16_lossy(chunk);
            for down in [true, false] {
                let e =
                    CGEvent::new_keyboard_event(source()?, 0, down).map_err(|()| failed("text"))?;
                e.set_string(&s);
                e.post(CGEventTapLocation::HID);
            }
        }
        Ok(())
    }
}

impl Default for MacInput {
    fn default() -> Self {
        Self::new()
    }
}

/// The modifier bits held, one each, in the order of [`modifier_keys`].
fn mod_bits(mods: u32) -> Vec<u32> {
    [SUPER, CTRL, ALT, SHIFT]
        .into_iter()
        .filter(|bit| mods & bit != 0)
        .collect()
}

impl Input for MacInput {
    fn name(&self) -> &'static str {
        "quartz"
    }

    fn set_screen(&self, w: i32, h: i32) {
        *crate::native::lock(&self.screen) = (w > 0 && h > 0).then_some((w, h));
    }

    fn click(&self, at: (i32, i32), button: Button, count: u8, mods: u32) -> Result<()> {
        let p = self.point(at);
        let (down, up, _, b) = mouse_types(button);
        self.mouse(CGEventType::MouseMoved, p, CGMouseButton::Left, 0, 0)?;
        for n in 1..=i64::from(count.max(1)) {
            self.mouse(down, p, b, mods, n)?;
            self.mouse(up, p, b, mods, n)?;
        }
        Ok(())
    }

    fn type_text(&self, text: &str) -> Result<()> {
        // Return and Tab are keys (a field acts on them); everything between them goes in as text
        let mut run = String::new();
        for c in text.chars() {
            let key = match c {
                '\n' | '\r' => Some(mac_keys::RETURN),
                '\t' => Some(mac_keys::TAB),
                _ => None,
            };
            match key {
                Some(k) => {
                    if !run.is_empty() {
                        self.unicode(&std::mem::take(&mut run))?;
                    }
                    self.tap(k, 0)?;
                }
                None => run.push(c),
            }
        }
        if run.is_empty() {
            Ok(())
        } else {
            self.unicode(&run)
        }
    }

    fn key(&self, mods: u32, keysym: u32) -> Result<()> {
        match mac_keys::code_of(keysym) {
            Some((code, shifted)) => self.tap(code, mods | if shifted { SHIFT } else { 0 }),
            // no key of its own: the character itself, when there is no modifier to hold with it
            None if mods & (CTRL | ALT | SUPER) == 0 && !(0xff00..=0xffff).contains(&keysym) => {
                let c = char::from_u32(keysym.checked_sub(0x0100_0000).unwrap_or(keysym));
                c.map_or_else(
                    || Err(Error::Failed(format!("no key for keysym {keysym:#x}"))),
                    |c| self.unicode(&c.to_string()),
                )
            }
            None => Err(Error::Failed(format!("no key for keysym {keysym:#x}"))),
        }
    }

    fn scroll(&self, at: (i32, i32), lines: i32) -> Result<()> {
        let p = self.point(at);
        self.mouse(CGEventType::MouseMoved, p, CGMouseButton::Left, 0, 0)?;
        // a Mac's wheel: positive is up
        let e = CGEvent::new_scroll_event(source()?, ScrollEventUnit::LINE, 1, -lines, 0, 0)
            .map_err(|()| failed("scroll"))?;
        e.set_location(p);
        e.post(CGEventTapLocation::HID);
        Ok(())
    }

    fn scroll_horizontal(&self, at: (i32, i32), lines: i32) -> Result<()> {
        let p = self.point(at);
        self.mouse(CGEventType::MouseMoved, p, CGMouseButton::Left, 0, 0)?;
        let e = CGEvent::new_scroll_event(source()?, ScrollEventUnit::LINE, 2, 0, -lines, 0)
            .map_err(|()| failed("scroll"))?;
        e.set_location(p);
        e.post(CGEventTapLocation::HID);
        Ok(())
    }

    fn wheel(&self, at: (i32, i32), turn: Turn, mods: u32) -> Result<()> {
        let p = self.point(at);
        self.mouse(CGEventType::MouseMoved, p, CGMouseButton::Left, 0, 0)?;
        // a Mac scrolls by pixels, up and left being positive
        let e =
            CGEvent::new_scroll_event(source()?, ScrollEventUnit::PIXEL, 2, -turn.dy, -turn.dx, 0)
                .map_err(|()| failed("scroll"))?;
        e.set_location(p);
        e.set_flags(flags(mods));
        e.post(CGEventTapLocation::HID);
        Ok(())
    }

    fn pointer(&self, at: (i32, i32), press: Option<(Button, bool)>, mods: u32) -> Result<()> {
        let p = self.point(at);
        let mut held = crate::native::lock(&self.held);
        match press {
            None => match *held {
                // moving with a button down is dragging
                Some(b) => {
                    let (_, _, dragged, mb) = mouse_types(b);
                    self.mouse(dragged, p, mb, mods, 0)
                }
                None => self.mouse(CGEventType::MouseMoved, p, CGMouseButton::Left, mods, 0),
            },
            Some((b, true)) => {
                let (down, _, _, mb) = mouse_types(b);
                *held = Some(b);
                self.mouse(down, p, mb, mods, 1)
            }
            Some((b, false)) => {
                let (_, up, _, mb) = mouse_types(b);
                *held = None;
                self.mouse(up, p, mb, mods, 1)
            }
        }
    }

    fn drag(&self, from: (i32, i32), to: (i32, i32)) -> Result<()> {
        self.pointer(from, None, 0)?;
        self.pointer(from, Some((Button::Left, true)), 0)?;
        for i in 1..=DRAG_STEPS {
            let at = (
                from.0 + (to.0 - from.0) * i / DRAG_STEPS,
                from.1 + (to.1 - from.1) * i / DRAG_STEPS,
            );
            std::thread::sleep(Duration::from_millis(8));
            self.pointer(at, None, 0)?;
        }
        self.pointer(to, Some((Button::Left, false)), 0)
    }

    fn cursor(&self) -> Option<(i32, i32)> {
        let at = CGEvent::new(source().ok()?).ok()?.location();
        let s = self.scale();
        Some(((at.x * s).round() as i32, (at.y * s).round() as i32))
    }

    fn front(&self) -> Option<App> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modifiers_go_down_in_one_order_with_their_flags() {
        let m = SHIFT | SUPER;
        assert_eq!(modifier_keys(m), vec![CMD_KEY, SHIFT_KEY]);
        assert_eq!(mod_bits(m), vec![SUPER, SHIFT]);
        let f = flags(m);
        assert!(f.contains(CGEventFlags::CGEventFlagCommand));
        assert!(f.contains(CGEventFlags::CGEventFlagShift));
        assert!(!f.contains(CGEventFlags::CGEventFlagControl));
    }
}
