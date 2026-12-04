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

use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_pointer::{Axis, AxisSource, ButtonState};
use wayland_client::protocol::{wl_registry::WlRegistry, wl_seat::WlSeat};
use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle, event_created_child};
use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::{
    zwp_virtual_keyboard_manager_v1::ZwpVirtualKeyboardManagerV1,
    zwp_virtual_keyboard_v1::ZwpVirtualKeyboardV1,
};
use wayland_protocols_wlr::foreign_toplevel::v1::client::{
    zwlr_foreign_toplevel_handle_v1::{self, ZwlrForeignToplevelHandleV1},
    zwlr_foreign_toplevel_manager_v1::{self, ZwlrForeignToplevelManagerV1},
};
use wayland_protocols_wlr::virtual_pointer::v1::client::{
    zwlr_virtual_pointer_manager_v1::ZwlrVirtualPointerManagerV1,
    zwlr_virtual_pointer_v1::ZwlrVirtualPointerV1,
};

use crate::backend::{App, Error, Result};
use crate::input::{Button, Input};
use crate::keys::keysym_of_char;
use crate::xkb::{Layout, chunks, layout, standard_syms};

const BTN_LEFT: u32 = 0x110;
const BTN_RIGHT: u32 = 0x111;
/// The gap between the events of one gesture, so the program sees them as separate.
const STEP: Duration = Duration::from_millis(12);
/// How long a key is held, and the pause after it.
const KEY_GAP: Duration = Duration::from_millis(25);

#[derive(Default)]
struct Top {
    title: String,
    app_id: String,
    activated: bool,
}

#[derive(Default)]
struct State {
    tops: HashMap<u32, Top>,
}

macro_rules! ignore_events {
    ($($iface:ty),*) => {$(
        impl Dispatch<$iface, ()> for State {
            fn event(_: &mut Self, _: &$iface, _: <$iface as Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
        }
    )*};
}
ignore_events!(
    WlSeat,
    ZwlrVirtualPointerManagerV1,
    ZwlrVirtualPointerV1,
    ZwpVirtualKeyboardManagerV1,
    ZwpVirtualKeyboardV1
);

impl Dispatch<WlRegistry, GlobalListContents> for State {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: <WlRegistry as Proxy>::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZwlrForeignToplevelManagerV1, ()> for State {
    fn event(
        _: &mut Self,
        _: &ZwlrForeignToplevelManagerV1,
        _: zwlr_foreign_toplevel_manager_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }

    event_created_child!(State, ZwlrForeignToplevelManagerV1, [
        zwlr_foreign_toplevel_manager_v1::EVT_TOPLEVEL_OPCODE => (ZwlrForeignToplevelHandleV1, ())
    ]);
}

impl Dispatch<ZwlrForeignToplevelHandleV1, ()> for State {
    fn event(
        state: &mut Self,
        handle: &ZwlrForeignToplevelHandleV1,
        event: zwlr_foreign_toplevel_handle_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use zwlr_foreign_toplevel_handle_v1::Event as E;
        let id = handle.id().protocol_id();
        match event {
            E::Title { title } => state.tops.entry(id).or_default().title = title,
            E::AppId { app_id } => state.tops.entry(id).or_default().app_id = app_id,
            E::State { state: bytes } => {
                // an array of u32, native endian; 2 is "activated"
                let on = bytes
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .any(|c| u32::from_ne_bytes(*c) == 2);
                state.tops.entry(id).or_default().activated = on;
            }
            E::Closed => {
                state.tops.remove(&id);
            }
            _ => {}
        }
    }
}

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
            .map_err(failed)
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
        if mods != 0 {
            kb.modifiers(mods, 0, 0, 0);
        }
        kb.key(self.now(), code, 1);
        std::thread::sleep(KEY_GAP);
        kb.key(self.now(), code, 0);
        // the end of every batch: nothing stays held
        kb.modifiers(0, 0, 0, 0);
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
                    self.tap(&kb, *code, 0);
                    std::thread::sleep(KEY_GAP);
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
        s.move_to(at, screen);
        if mods != 0 {
            s.shared.modifiers(mods, 0, 0, 0);
        }
        std::thread::sleep(STEP);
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
        for c in text.chars() {
            let sym = keysym_of_char(c);
            if let Some(code) = s.codes.get(&sym).copied() {
                if !extra.is_empty() {
                    s.type_extra(&std::mem::take(&mut extra))?;
                }
                let kb = s.shared.clone();
                s.tap(&kb, code, 0);
                std::thread::sleep(KEY_GAP);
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
        let screen = self.screen();
        let mut s = lock(&self.session);
        s.move_to(at, screen);
        s.pointer.axis_source(AxisSource::Wheel);
        s.pointer.axis_discrete(
            s.now(),
            Axis::VerticalScroll,
            f64::from(lines) * 10.0,
            lines,
        );
        s.pointer.frame();
        s.flush()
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
        s.move_to(from, screen);
        std::thread::sleep(STEP);
        s.button(BTN_LEFT, true);
        for i in 1..=8 {
            std::thread::sleep(STEP);
            let p = (
                from.0 + (to.0 - from.0) * i / 8,
                from.1 + (to.1 - from.1) * i / 8,
            );
            s.move_to(p, screen);
        }
        std::thread::sleep(STEP);
        s.button(BTN_LEFT, false);
        s.flush()
    }

    fn cursor(&self) -> Option<(i32, i32)> {
        if self.no_hyprctl.load(Ordering::Relaxed) {
            return None;
        }
        let out = std::process::Command::new("hyprctl")
            .args(["-j", "cursorpos"])
            .envs(self.env.iter().map(|(k, v)| (k, v)))
            .output()
            .ok()
            .filter(|o| o.status.success());
        let pos = out.and_then(|o| {
            let v: serde_json::Value = serde_json::from_slice(&o.stdout).ok()?;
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
