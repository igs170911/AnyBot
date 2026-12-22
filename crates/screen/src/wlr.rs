//! Driving a wlroots desktop (Hyprland, Sway…) with the compositor's own
//! virtual devices: `zwlr_virtual_pointer_v1` and `zwp_virtual_keyboard_v1`.
//! No permission is asked and no window pops up. The program in front comes
//! from `zwlr_foreign_toplevel_management_v1`.

use std::collections::HashMap;
use std::io::Write;
use std::os::fd::AsFd;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use wayland_client::globals::registry_queue_init;
use wayland_client::protocol::wl_pointer::{Axis, AxisSource, ButtonState};
use wayland_client::protocol::wl_seat::WlSeat;
use wayland_client::{Connection, EventQueue};
use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::{
    zwp_virtual_keyboard_manager_v1::ZwpVirtualKeyboardManagerV1,
    zwp_virtual_keyboard_v1::ZwpVirtualKeyboardV1,
};
use wayland_protocols_wlr::foreign_toplevel::v1::client::zwlr_foreign_toplevel_manager_v1::ZwlrForeignToplevelManagerV1;
use wayland_protocols_wlr::virtual_pointer::v1::client::{
    zwlr_virtual_pointer_manager_v1::ZwlrVirtualPointerManagerV1,
    zwlr_virtual_pointer_v1::ZwlrVirtualPointerV1,
};

use crate::backend::{App, Error, Result};
use crate::input::{Button, Input};
use crate::keys::{ALT, SHIFT, keysym_of_char};
use crate::xkb::{Layout, chunks, layout, standard_syms};

const BTN_LEFT: u32 = 0x110;
const BTN_RIGHT: u32 = 0x111;
/// The gap between the events of one gesture, so the program sees them as separate.
const STEP: Duration = Duration::from_millis(12);
/// How long the compositor is given to move the pointer into a window before the wheel turns.
const ENTER: Duration = Duration::from_millis(60);
/// How long a key of a shortcut is held.
const TAB: u32 = 0xff09;
const KEY_GAP: Duration = Duration::from_millis(25);
/// How long a typed character's key is held, and the pause after it: typing is a stream of keys the compositor queues in
/// order, so it needs no more than a moment between two (#533: 25 and 25 made 20 characters a second).
const TYPE_GAP: Duration = Duration::from_millis(5);
/// After this many typed characters the connection is flushed, so the queue never gets long.
const TYPE_BATCH: usize = 24;

mod state;
use state::State;

/// What connecting to the Wayland desktop found.
pub enum Probe {
    /// There is no Wayland desktop to talk to.
    NoWayland,
    /// There is one, but it does not offer the virtual devices (GNOME, KDE).
    Unsupported,
    /// The devices are there.
    Ready(Box<Wlr>),
}

struct Session {
    conn: Connection,
    queue: EventQueue<State>,
    state: State,
    pointer: ZwlrVirtualPointerV1,
    keyboards: ZwpVirtualKeyboardManagerV1,
    seat: WlSeat,
    /// The one keyboard of the connection, with the full standard layout.
    shared: ZwpVirtualKeyboardV1,
    /// Which key (evdev code) the shared keyboard has for a keysym.
    codes: HashMap<u32, u32>,
    start: Instant,
}

/// The virtual pointer and keyboard of one wlroots desktop.
pub struct Wlr {
    session: Mutex<Session>,
    /// Variables `hyprctl` needs when this program did not start from the desktop.
    env: Vec<(String, String)>,
    screen: Mutex<(i32, i32)>,
    no_hyprctl: AtomicBool,
}

fn failed(why: impl std::fmt::Display) -> Error {
    Error::Failed(format!("wayland: {why}"))
}

/// Connect to the desktop the environment names and bind what is needed.
pub fn probe() -> Probe {
    match Connection::connect_to_env() {
        Ok(conn) => probe_on(conn, Vec::new()),
        Err(_) => Probe::NoWayland,
    }
}

/// The same for the Wayland socket `name` of the runtime folder `runtime`; `env` is what the programs started for it need.
pub fn probe_at(runtime: &std::path::Path, name: &str, env: Vec<(String, String)>) -> Probe {
    let Ok(stream) = std::os::unix::net::UnixStream::connect(runtime.join(name)) else {
        return Probe::NoWayland;
    };
    match Connection::from_socket(stream) {
        Ok(conn) => probe_on(conn, env),
        Err(_) => Probe::NoWayland,
    }
}

fn probe_on(conn: Connection, env: Vec<(String, String)>) -> Probe {
    let Ok((globals, mut queue)) = registry_queue_init::<State>(&conn) else {
        return Probe::NoWayland;
    };
    let qh = queue.handle();
    let bound = (|| {
        let seat: WlSeat = globals.bind(&qh, 1..=1, ()).ok()?;
        let pm: ZwlrVirtualPointerManagerV1 = globals.bind(&qh, 1..=2, ()).ok()?;
        let km: ZwpVirtualKeyboardManagerV1 = globals.bind(&qh, 1..=1, ()).ok()?;
        let pointer = pm.create_virtual_pointer(Some(&seat), &qh, ());
        Some((pointer, km, seat))
    })();
    let Some((pointer, keyboards, seat)) = bound else {
        return Probe::Unsupported;
    };
    // the list of windows is nice to have, not needed
    let _: std::result::Result<ZwlrForeignToplevelManagerV1, _> = globals.bind(&qh, 1..=3, ());
    let mut state = State::default();
    let _ = queue.roundtrip(&mut state);
    let std_layout = layout(&standard_syms());
    let shared = keyboards.create_virtual_keyboard(&seat, &qh, ());
    if send_layout(&shared, &std_layout).is_err() {
        return Probe::Unsupported;
    }
    let mut session = Session {
        conn,
        queue,
        state,
        pointer,
        keyboards,
        seat,
        shared,
        codes: std_layout.code_of,
        start: Instant::now(),
    };
    // the programs must have the layout before the first key, and nothing is held
    if session.flush().is_err() {
        return Probe::Unsupported;
    }
    session.shared.modifiers(0, 0, 0, 0);
    Probe::Ready(Box::new(Wlr {
        session: Mutex::new(session),
        env,
        screen: Mutex::new((0, 0)),
        no_hyprctl: AtomicBool::new(false),
    }))
}

impl Session {
    fn now(&self) -> u32 {
        (self.start.elapsed().as_millis() & 0xffff_ffff) as u32
    }

    fn flush(&mut self) -> Result<()> {
        self.queue
            .roundtrip(&mut self.state)
            .map(|_| ())
            .map_err(|e| Error::Gone(format!("wayland: {e}")))
    }

    fn move_to(&self, at: (i32, i32), screen: (i32, i32)) {
        let (w, h) = (screen.0.max(1) as u32, screen.1.max(1) as u32);
        let x = at.0.clamp(0, screen.0.max(1) - 1) as u32;
        let y = at.1.clamp(0, screen.1.max(1) - 1) as u32;
        self.pointer.motion_absolute(self.now(), x, y, w, h);
        self.pointer.frame();
    }

    fn button(&self, button: u32, down: bool) {
        let s = if down {
            ButtonState::Pressed
        } else {
            ButtonState::Released
        };
        self.pointer.button(self.now(), button, s);
        self.pointer.frame();
    }

    /// A short-lived keyboard whose layout holds exactly these keysyms (for characters the
    /// shared layout has no key for). A compositor sends a client a new layout only for a
    /// new keyboard.
    fn temporary(&mut self, syms: &[u32]) -> Result<(ZwpVirtualKeyboardV1, Layout)> {
        let kb = self
            .keyboards
            .create_virtual_keyboard(&self.seat, &self.queue.handle(), ());
        let l = layout(syms);
        send_layout(&kb, &l)?;
        self.flush()?;
        std::thread::sleep(STEP * 4);
        Ok((kb, l))
    }

    /// Press and let go of one key; the modifiers are held for it alone.
    fn tap(&self, kb: &ZwpVirtualKeyboardV1, code: u32, mods: u32) {
        self.tap_for(kb, code, mods, KEY_GAP);
    }

    /// The same, holding the key for `hold`.
    fn tap_for(&self, kb: &ZwpVirtualKeyboardV1, code: u32, mods: u32, hold: Duration) {
        if mods != 0 {
            kb.modifiers(mods, 0, 0, 0);
        }
        kb.key(self.now(), code, 1);
        std::thread::sleep(hold);
        kb.key(self.now(), code, 0);
        // the end of every batch: nothing stays held
        kb.modifiers(0, 0, 0, 0);
    }

    /// Bring the window after (or, going back, before) the one in front to the front; `false` when there is no other.
    fn next_window(&mut self, back: bool) -> Result<bool> {
        // only the windows of the program in front: the list does not say which workspace a window is on, and a
        // switch must not carry the screen to another workspace or into someone else's window
        let front = self
            .state
            .tops
            .values()
            .find(|t| t.activated)
            .map(|t| t.app_id.clone())
            .unwrap_or_default();
        let mut ids: Vec<u32> = self
            .state
            .tops
            .iter()
            .filter(|(_, t)| t.handle.is_some() && !front.is_empty() && t.app_id == front)
            .map(|(id, _)| *id)
            .collect();
        ids.sort_unstable();
        let here = ids
            .iter()
            .position(|id| self.state.tops.get(id).is_some_and(|t| t.activated));
        let n = ids.len();
        let Some(at) = here.filter(|_| n > 1) else {
            return Ok(false);
        };
        let to = if back { (at + n - 1) % n } else { (at + 1) % n };
        if let Some(handle) = ids
            .get(to)
            .and_then(|id| self.state.tops.get(id))
            .and_then(|t| t.handle.as_ref())
        {
            handle.activate(&self.seat);
        }
        self.flush()?;
        Ok(true)
    }

    /// Type keysyms the shared layout lacks, through a temporary keyboard.
    fn type_extra(&mut self, syms: &[u32]) -> Result<()> {
        for part in chunks(syms) {
            let mut used: Vec<u32> = Vec::new();
            for &sym in part {
                if !used.contains(&sym) {
                    used.push(sym);
                }
            }
            let (kb, l) = self.temporary(&used)?;
            for sym in part {
                if let Some(code) = l.code_of.get(sym) {
                    self.tap_for(&kb, *code, 0, TYPE_GAP);
                    std::thread::sleep(TYPE_GAP);
                }
            }
            kb.modifiers(0, 0, 0, 0);
            kb.destroy();
            self.flush()?;
        }
        Ok(())
    }
}

/// Give a virtual keyboard its layout.
fn send_layout(kb: &ZwpVirtualKeyboardV1, l: &Layout) -> Result<()> {
    let fd = rustix::fs::memfd_create("anybot-keymap", rustix::fs::MemfdFlags::CLOEXEC)
        .map_err(failed)?;
    let mut file = std::fs::File::from(fd);
    file.write_all(l.text.as_bytes()).map_err(failed)?;
    file.write_all(&[0]).map_err(failed)?;
    // 1 = xkb text format v1
    kb.keymap(1, file.as_fd(), (l.text.len() + 1) as u32);
    Ok(())
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Wlr {
    fn screen(&self) -> (i32, i32) {
        *lock(&self.screen)
    }

    fn scroll_axis(&self, at: (i32, i32), axis: Axis, lines: i32) -> Result<()> {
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
            .axis_discrete(s.now(), axis, f64::from(lines) * 10.0, lines);
        s.pointer.frame();
        s.flush()
    }
}

impl Input for Wlr {
    fn name(&self) -> &'static str {
        "wlr"
    }

    fn set_screen(&self, w: i32, h: i32) {
        *lock(&self.screen) = (w, h);
    }

    fn click(&self, at: (i32, i32), button: Button, count: u8, mods: u32) -> Result<()> {
        let screen = self.screen();
        let code = if button == Button::Right {
            BTN_RIGHT
        } else {
            BTN_LEFT
        };
        let mut s = lock(&self.session);
        // a toolkit picks the item under the pointer from motion inside the window, not from the pointer
        // arriving: come in beside the point, then land on it, and give it a moment before the press
        s.move_to((at.0 - 2, at.1), screen);
        std::thread::sleep(STEP);
        s.move_to(at, screen);
        s.flush()?;
        std::thread::sleep(ENTER);
        if mods != 0 {
            s.shared.modifiers(mods, 0, 0, 0);
        }
        for _ in 0..count.max(1) {
            s.button(code, true);
            std::thread::sleep(STEP);
            s.button(code, false);
            std::thread::sleep(STEP);
        }
        s.shared.modifiers(0, 0, 0, 0);
        s.flush()
    }

    fn type_text(&self, text: &str) -> Result<()> {
        let mut s = lock(&self.session);
        let mut extra: Vec<u32> = Vec::new();
        for (i, c) in text.chars().enumerate() {
            let sym = keysym_of_char(c);
            if let Some(code) = s.codes.get(&sym).copied() {
                if !extra.is_empty() {
                    s.type_extra(&std::mem::take(&mut extra))?;
                }
                let kb = s.shared.clone();
                s.tap_for(&kb, code, 0, TYPE_GAP);
                std::thread::sleep(TYPE_GAP);
                if i % TYPE_BATCH == TYPE_BATCH - 1 {
                    s.flush()?;
                }
            } else {
                extra.push(sym);
            }
        }
        if !extra.is_empty() {
            s.type_extra(&extra)?;
        }
        s.flush()
    }

    fn key(&self, mods: u32, keysym: u32) -> Result<()> {
        let mut s = lock(&self.session);
        // Alt+Tab: the compositor does not see a held Alt that only a modifiers event says is down (Hyprland's own
        // Alt+Tab never fired from here, #533), so the next window is asked for in its own protocol
        if keysym == TAB
            && (mods == ALT || mods == ALT | SHIFT)
            && s.next_window(mods & SHIFT != 0)?
        {
            return Ok(());
        }
        if let Some(code) = s.codes.get(&keysym).copied() {
            let kb = s.shared.clone();
            s.tap(&kb, code, mods);
            return s.flush();
        }
        let (kb, l) = s.temporary(&[keysym])?;
        if let Some(code) = l.code_of.get(&keysym) {
            s.tap(&kb, *code, mods);
        }
        kb.destroy();
        s.flush()
    }

    fn scroll(&self, at: (i32, i32), lines: i32) -> Result<()> {
        self.scroll_axis(at, Axis::VerticalScroll, lines)
    }

    fn scroll_horizontal(&self, at: (i32, i32), lines: i32) -> Result<()> {
        self.scroll_axis(at, Axis::HorizontalScroll, lines)
    }

    fn pointer(&self, at: (i32, i32), press: Option<(Button, bool)>, mods: u32) -> Result<()> {
        let screen = self.screen();
        let mut s = lock(&self.session);
        s.move_to(at, screen);
        if let Some((button, down)) = press {
            let code = if button == Button::Right {
                BTN_RIGHT
            } else {
                BTN_LEFT
            };
            if mods != 0 {
                s.shared.modifiers(mods, 0, 0, 0);
            }
            s.button(code, down);
            if mods != 0 {
                s.shared.modifiers(0, 0, 0, 0);
            }
        }
        s.flush()
    }

    fn drag(&self, from: (i32, i32), to: (i32, i32)) -> Result<()> {
        let screen = self.screen();
        let mut s = lock(&self.session);
        s.move_to((from.0 - 2, from.1), screen);
        std::thread::sleep(STEP);
        s.move_to(from, screen);
        s.flush()?;
        std::thread::sleep(ENTER);
        s.button(BTN_LEFT, true);
        // a toolkit starts a drag only after the pointer has gone some way with the button down, and the place to
        // drop shows itself only after the pointer has rested on it
        for i in 1..=16 {
            std::thread::sleep(STEP);
            let p = (
                from.0 + (to.0 - from.0) * i / 16,
                from.1 + (to.1 - from.1) * i / 16,
            );
            s.move_to(p, screen);
            s.flush()?;
        }
        std::thread::sleep(ENTER);
        s.button(BTN_LEFT, false);
        s.flush()
    }

    fn front_pid(&self) -> Option<u32> {
        if self.no_hyprctl.load(Ordering::Relaxed) {
            return None;
        }
        let v = crate::locate::hyprctl_json(&self.env, "activewindow")?;
        u32::try_from(v.get("pid")?.as_i64()?).ok()
    }

    fn cursor(&self) -> Option<(i32, i32)> {
        if self.no_hyprctl.load(Ordering::Relaxed) {
            return None;
        }
        let pos = crate::locate::hyprctl_json(&self.env, "cursorpos").and_then(|v| {
            Some((
                i32::try_from(v.get("x")?.as_i64()?).ok()?,
                i32::try_from(v.get("y")?.as_i64()?).ok()?,
            ))
        });
        if pos.is_none() {
            self.no_hyprctl.store(true, Ordering::Relaxed);
        }
        pos
    }

    fn front(&self) -> Option<App> {
        let mut s = lock(&self.session);
        let _ = s.conn.flush();
        let Session { queue, state, .. } = &mut *s;
        let _ = queue.roundtrip(state);
        let top = state
            .tops
            .values()
            .find(|t| t.activated && !t.app_id.is_empty())?;
        Some(App {
            program: top.app_id.clone(),
            title: top.title.clone(),
        })
    }
}
