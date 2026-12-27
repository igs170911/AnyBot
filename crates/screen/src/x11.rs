//! Driving an X11 desktop with the XTest extension: the pointer and keys are
//! sent as if a real device made them. The program in front is the window
//! `_NET_ACTIVE_WINDOW` names.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use x11rb::connection::Connection;
use x11rb::errors::ReplyError;
use x11rb::protocol::screensaver::ConnectionExt as _;
use x11rb::protocol::xproto::{
    AtomEnum, ConnectionExt as _, GetKeyboardMappingReply, Keycode, Window,
};
use x11rb::protocol::xtest::ConnectionExt as _;
use x11rb::rust_connection::RustConnection;

use crate::backend::{App, Error, Result};
use crate::input::{Button, Input, Turn};
use crate::keys::{ALT, CTRL, SHIFT, SUPER};
use crate::user::Activity;

const KEY_PRESS: u8 = 2;
const KEY_RELEASE: u8 = 3;
const BUTTON_PRESS: u8 = 4;
const BUTTON_RELEASE: u8 = 5;
const MOTION: u8 = 6;
const STEP: Duration = Duration::from_millis(8);
/// How long a drag rests where it starts and where it ends: a toolkit shows where a drop can land only after the
/// pointer has rested on it (GTK 4 in GNOME's file manager drops nothing when the button comes up at once).
const DRAG_REST: Duration = Duration::from_millis(120);

/// The XTest connection of one X11 desktop.
pub struct X11 {
    conn: RustConnection,
    root: Window,
    lock: Mutex<()>,
    drawn: Mutex<shot::Drawn>,
    /// What the person's wheel turned that was not a whole notch yet, across and down.
    turned: Mutex<(i32, i32)>,
    /// When the person's mouse and keyboard are watched (the real desktop, not the Bot's own): when they last were used.
    user: Option<Arc<Activity>>,
}

fn failed(why: impl std::fmt::Display) -> Error {
    Error::Failed(format!("x11: {why}"))
}

/// The X server ended (or dropped us): this connection never works again.
fn gone(why: impl std::fmt::Display) -> Error {
    Error::Gone(format!("x11: {why}"))
}

/// Why a reply did not come: the server said no, or it is not there any more.
fn no_reply(e: ReplyError) -> Error {
    match e {
        ReplyError::ConnectionError(e) => gone(e),
        ReplyError::X11Error(_) => failed(e),
    }
}

/// The keys of the modifiers in `mods` on the keyboard map `map` (its first key `first`).
fn modifier_keys_in(
    map: &GetKeyboardMappingReply,
    first: Keycode,
    mods: u32,
) -> Result<Vec<Keycode>> {
    let mut out = Vec::new();
    for (bit, sym) in [
        (SHIFT, 0xffe1),
        (CTRL, 0xffe3),
        (ALT, 0xffe9),
        (SUPER, 0xffeb),
    ] {
        if mods & bit != 0 {
            out.push(
                find(map, first, sym)
                    .ok_or_else(|| failed("no modifier key"))?
                    .0,
            );
        }
    }
    Ok(out)
}

/// Connect to the X11 desktop of this session when it has XTest.
pub fn probe() -> Option<X11> {
    let x = probe_display(None)?;
    // the session's own desktop is a person's: they are watched (the Bot's own Xvfb is opened through `probe_display`)
    Some(match RustConnection::connect(None) {
        Ok((second, _)) => x.watching_person(second),
        Err(_) => x,
    })
}

/// The same for the display `name` (`:0`).
pub fn probe_display(name: Option<&str>) -> Option<X11> {
    let (conn, num) = RustConnection::connect(name).ok()?;
    from_connection(conn, num)
}

/// The same on a connection already made (to screen `num`).
pub fn from_connection(conn: RustConnection, num: usize) -> Option<X11> {
    let screen = conn.setup().roots.get(num)?;
    let root = screen.root;
    conn.xtest_get_version(2, 2).ok()?.reply().ok()?;
    Some(X11 {
        conn,
        root,
        lock: Mutex::new(()),
        drawn: Mutex::default(),
        turned: Mutex::default(),
        user: None,
    })
}

impl X11 {
    /// Watch the person's mouse and keyboard on this desktop through `second`, another connection to it (XInput2 raw
    /// events); without XInput2 the person is not seen, as before.
    #[must_use]
    pub fn watching_person(mut self, second: RustConnection) -> Self {
        let activity = Arc::new(Activity::new());
        if watch::start(second, self.root, &activity).is_some() {
            self.user = Some(activity);
        }
        self
    }

    /// Whether this X server is a Wayland desktop's Xwayland: XTest there presses only X windows, never the
    /// Wayland ones, so it cannot drive that desktop.
    pub fn is_xwayland(&self) -> bool {
        self.conn
            .query_extension(b"XWAYLAND")
            .ok()
            .and_then(|c| c.reply().ok())
            .is_some_and(|r| r.present)
    }

    /// How long ago someone used this desktop's mouse or keyboard, in milliseconds; `None` when the server
    /// cannot say (no MIT-SCREEN-SAVER extension).
    pub fn idle_ms(&self) -> Option<u32> {
        self.conn
            .screensaver_query_info(self.root)
            .ok()?
            .reply()
            .ok()
            .map(|r| r.ms_since_user_input)
    }

    /// The accessibility bus this desktop's programs publish their elements on (the root window's `AT_SPI_BUS`):
    /// the driver must read that one, not the bus of the session it was started from.
    pub fn accessibility_bus(&self) -> Option<String> {
        let atom = self
            .conn
            .intern_atom(true, b"AT_SPI_BUS")
            .ok()?
            .reply()
            .ok()?
            .atom;
        if atom == 0 {
            return None;
        }
        let reply = self
            .conn
            .get_property(false, self.root, atom, AtomEnum::STRING, 0, 1024)
            .ok()?
            .reply()
            .ok()?;
        String::from_utf8(reply.value)
            .ok()
            .filter(|s| !s.is_empty())
    }
}

/// Where a keysym is on the keyboard: the key, and whether Shift is held.
fn find(map: &GetKeyboardMappingReply, first: Keycode, sym: u32) -> Option<(Keycode, bool)> {
    let per = usize::from(map.keysyms_per_keycode).max(1);
    for (i, row) in map.keysyms.chunks(per).enumerate() {
        let code = Keycode::try_from(i).ok()?.checked_add(first)?;
        if row.first() == Some(&sym) {
            return Some((code, false));
        }
        if row.get(1) == Some(&sym) {
            return Some((code, true));
        }
    }
    None
}

impl X11 {
    fn fake(&self, kind: u8, detail: u8, x: i16, y: i16) -> Result<()> {
        self.conn
            .xtest_fake_input(kind, detail, 0, self.root, x, y, 0)
            .map_err(gone)?;
        Ok(())
    }

    fn sync(&self) -> Result<()> {
        self.conn.flush().map_err(gone)?;
        self.conn
            .get_input_focus()
            .map_err(gone)?
            .reply()
            .map_err(no_reply)?;
        Ok(())
    }

    fn move_to(&self, at: (i32, i32)) -> Result<()> {
        let x = i16::try_from(at.0).map_err(failed)?;
        let y = i16::try_from(at.1).map_err(failed)?;
        self.fake(MOTION, 0, x, y)
    }

    fn map(&self) -> Result<(GetKeyboardMappingReply, Keycode)> {
        let setup = self.conn.setup();
        let (min, max) = (setup.min_keycode, setup.max_keycode);
        let reply = self
            .conn
            .get_keyboard_mapping(min, max - min + 1)
            .map_err(failed)?
            .reply()
            .map_err(failed)?;
        Ok((reply, min))
    }

    fn modifier_keys(&self, mods: u32) -> Result<Vec<Keycode>> {
        let (map, first) = self.map()?;
        modifier_keys_in(&map, first, mods)
    }

    /// Press and release one keysym, binding a spare key to it when no key makes it.
    fn press_sym(&self, sym: u32, held: &[Keycode]) -> Result<()> {
        let keyboard = self.map()?;
        self.press_sym_on(&keyboard, sym, held)
    }

    /// The same with the keyboard's map already read (typing reads it once for all its characters: a key borrowed
    /// for a character is given back before the next, so the map stays true).
    fn press_sym_on(
        &self,
        (map, first): &(GetKeyboardMappingReply, Keycode),
        sym: u32,
        held: &[Keycode],
    ) -> Result<()> {
        let (map, first) = (map, *first);
        let (code, shift, borrowed) = if let Some((c, s)) = find(map, first, sym) {
            (c, s, None)
        } else {
            let per = usize::from(map.keysyms_per_keycode).max(1);
            let spare = map
                .keysyms
                .chunks(per)
                .position(|r| r.iter().all(|&s| s == 0))
                .and_then(|i| Keycode::try_from(i).ok())
                .and_then(|i| i.checked_add(first))
                .ok_or_else(|| failed("no spare key"))?;
            let syms = vec![sym; per];
            self.conn
                .change_keyboard_mapping(1, spare, u8::try_from(per).map_err(failed)?, &syms)
                .map_err(failed)?;
            self.sync()?;
            (spare, false, Some((spare, per)))
        };
        let shift_key = if shift {
            extra_shift(held, modifier_keys_in(map, first, SHIFT)?)
        } else {
            Vec::new()
        };
        for k in held.iter().chain(&shift_key) {
            self.fake(KEY_PRESS, *k, 0, 0)?;
        }
        self.fake(KEY_PRESS, code, 0, 0)?;
        self.fake(KEY_RELEASE, code, 0, 0)?;
        for k in held.iter().chain(&shift_key).rev() {
            self.fake(KEY_RELEASE, *k, 0, 0)?;
        }
        self.sync()?;
        std::thread::sleep(STEP);
        if let Some((spare, per)) = borrowed {
            let none = vec![0u32; per];
            self.conn
                .change_keyboard_mapping(1, spare, u8::try_from(per).map_err(failed)?, &none)
                .map_err(failed)?;
            self.sync()?;
        }
        Ok(())
    }

    fn atom(&self, name: &str) -> Option<u32> {
        Some(
            self.conn
                .intern_atom(false, name.as_bytes())
                .ok()?
                .reply()
                .ok()?
                .atom,
        )
    }

    fn property(&self, w: Window, name: &str, kind: impl Into<u32>) -> Option<Vec<u8>> {
        let prop = self.atom(name)?;
        let r = self
            .conn
            .get_property(false, w, prop, kind, 0, 1024)
            .ok()?
            .reply()
            .ok()?;
        Some(r.value)
    }
}

/// Shift keycodes to press for a shifted keysym, excluding any already held.
pub(crate) fn extra_shift(held: &[Keycode], shift_keys: Vec<Keycode>) -> Vec<Keycode> {
    shift_keys
        .into_iter()
        .filter(|k| !held.contains(k))
        .collect()
}

fn guard(m: &Mutex<()>) -> std::sync::MutexGuard<'_, ()> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Input for X11 {
    fn name(&self) -> &'static str {
        "x11"
    }

    fn set_screen(&self, _w: i32, _h: i32) {}

    fn click(&self, at: (i32, i32), button: Button, count: u8, mods: u32) -> Result<()> {
        let _g = guard(&self.lock);
        let held = self.modifier_keys(mods)?;
        self.move_to(at)?;
        for k in &held {
            self.fake(KEY_PRESS, *k, 0, 0)?;
        }
        let b = if button == Button::Right { 3 } else { 1 };
        for _ in 0..count.max(1) {
            self.fake(BUTTON_PRESS, b, 0, 0)?;
            self.fake(BUTTON_RELEASE, b, 0, 0)?;
        }
        for k in held.iter().rev() {
            self.fake(KEY_RELEASE, *k, 0, 0)?;
        }
        self.sync()
    }

    fn type_text(&self, text: &str) -> Result<()> {
        let _g = guard(&self.lock);
        self.type_all(text)
    }

    fn key(&self, mods: u32, keysym: u32) -> Result<()> {
        let _g = guard(&self.lock);
        let held = self.modifier_keys(mods)?;
        self.press_sym(keysym, &held)
    }

    fn scroll(&self, at: (i32, i32), lines: i32) -> Result<()> {
        let _g = guard(&self.lock);
        self.wheel(at, if lines < 0 { 4 } else { 5 }, lines.unsigned_abs())
    }

    fn scroll_horizontal(&self, at: (i32, i32), lines: i32) -> Result<()> {
        let _g = guard(&self.lock);
        self.wheel(at, if lines < 0 { 6 } else { 7 }, lines.unsigned_abs())
    }

    fn pointer(&self, at: (i32, i32), press: Option<(Button, bool)>, mods: u32) -> Result<()> {
        let _g = guard(&self.lock);
        self.move_to(at)?;
        if let Some((button, down)) = press {
            let b = match button {
                Button::Left => 1,
                Button::Middle => 2,
                Button::Right => 3,
            };
            self.with_mods(mods, || {
                self.fake(if down { BUTTON_PRESS } else { BUTTON_RELEASE }, b, 0, 0)
            })?;
        }
        self.sync()
    }

    fn wheel(&self, at: (i32, i32), turn: Turn, mods: u32) -> Result<()> {
        let _g = guard(&self.lock);
        self.wheel_by_person(at, turn, mods)
    }

    fn holds(&self, keysym: u32) -> bool {
        // the keys that make no character: those are typed, past the desktop's input method
        (0xff00..=0xffff).contains(&keysym)
    }

    fn hold(&self, keysym: u32, down: bool) -> Result<()> {
        let _g = guard(&self.lock);
        let (map, first) = self.map()?;
        let (key, _) = find(&map, first, keysym).ok_or_else(|| failed("no such key"))?;
        self.fake(if down { KEY_PRESS } else { KEY_RELEASE }, key, 0, 0)?;
        self.sync()
    }

    fn drag(&self, from: (i32, i32), to: (i32, i32)) -> Result<()> {
        let _g = guard(&self.lock);
        self.drag_between(from, to)
    }

    fn user_activity(&self) -> Option<Arc<Activity>> {
        self.user.clone()
    }

    fn cursor(&self) -> Option<(i32, i32)> {
        let r = self.conn.query_pointer(self.root).ok()?.reply().ok()?;
        Some((i32::from(r.root_x), i32::from(r.root_y)))
    }

    fn gtk_frame_extents(&self, window_id: i64) -> Option<(i32, i32)> {
        let w = u32::try_from(window_id).ok()?;
        let raw = self.property(w, "_GTK_FRAME_EXTENTS", AtomEnum::CARDINAL)?;
        parse_extents(&raw)
    }

    fn close_window(&self, id: i64) -> bool {
        self.ask_to_close(id).is_some()
    }

    fn front(&self) -> Option<App> {
        let raw = self.property(self.root, "_NET_ACTIVE_WINDOW", AtomEnum::WINDOW)?;
        let w = u32::from_ne_bytes(raw.get(..4)?.try_into().ok()?);
        if w == 0 {
            return None;
        }
        let class = self.property(w, "WM_CLASS", AtomEnum::STRING)?;
        let program = class
            .split(|b| *b == 0)
            .nth(1)
            .map(|c| String::from_utf8_lossy(c).into_owned())
            .filter(|c| !c.is_empty())?;
        let utf8 = self.atom("UTF8_STRING")?;
        let title = self
            .property(w, "_NET_WM_NAME", utf8)
            .map(|t| String::from_utf8_lossy(&t).into_owned())
            .unwrap_or_default();
        Some(App { program, title })
    }
}

fn parse_extents(raw: &[u8]) -> Option<(i32, i32)> {
    if raw.len() < 16 {
        return None;
    }
    let left = i32::try_from(u32::from_ne_bytes(raw[0..4].try_into().ok()?)).ok()?;
    let top = i32::try_from(u32::from_ne_bytes(raw[8..12].try_into().ok()?)).ok()?;
    (left > 0 || top > 0).then_some((left, top))
}

mod close;
mod shm;
mod shot;
mod typing;
#[cfg(test)]
mod typing_tests;
mod watch;
mod wheel;

#[cfg(test)]
mod tests {
    use super::*;

    fn map(per: u8, syms: Vec<u32>) -> GetKeyboardMappingReply {
        GetKeyboardMappingReply {
            keysyms_per_keycode: per,
            sequence: 0,
            keysyms: syms,
        }
    }

    #[test]
    fn a_keysym_is_found_on_its_key_with_or_without_shift() {
        let m = map(2, vec![0x61, 0x41, 0x62, 0x42]);
        assert_eq!(find(&m, 8, 0x61), Some((8, false)));
        assert_eq!(find(&m, 8, 0x42), Some((9, true)));
        assert_eq!(find(&m, 8, 0x63), None);
    }

    #[test]
    fn gtk_frame_extents_reads_left_and_top_margins() {
        let mut raw = Vec::new();
        for n in [16u32, 16, 10, 32] {
            raw.extend_from_slice(&n.to_ne_bytes());
        }
        assert_eq!(parse_extents(&raw), Some((16, 10)));
        assert_eq!(parse_extents(&[0; 16]), None);
        assert_eq!(parse_extents(&[1; 8]), None);
    }
}
