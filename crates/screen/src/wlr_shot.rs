//! Looking at a wlroots desktop (Hyprland, Sway…) with `zwlr_screencopy_manager_v1`: the compositor copies the
//! whole output into a shared memory file, which is read back with plain file reads (no mapping, no unsafe).

use std::os::fd::AsFd;
use std::os::unix::fs::FileExt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use wayland_client::backend::WaylandError;
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_buffer::WlBuffer;
use wayland_client::protocol::wl_output::WlOutput;
use wayland_client::protocol::wl_registry::WlRegistry;
use wayland_client::protocol::wl_shm::{self, WlShm};
use wayland_client::protocol::wl_shm_pool::WlShmPool;
use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle, WEnum};
use wayland_protocols_wlr::output_power_management::v1::client::{
    zwlr_output_power_manager_v1::ZwlrOutputPowerManagerV1,
    zwlr_output_power_v1::{self, Mode, ZwlrOutputPowerV1},
};
use wayland_protocols_wlr::screencopy::v1::client::{
    zwlr_screencopy_frame_v1::{self, ZwlrScreencopyFrameV1},
    zwlr_screencopy_manager_v1::ZwlrScreencopyManagerV1,
};

use crate::backend::{Error, NotReady, Result};
use crate::frame::Frame;
use crate::shoot::{Raw, Shoot};

/// The longest a copy may take: a screen that is switched off draws nothing, and its copy would never come.
const COPY_WITHIN: Duration = Duration::from_millis(700);
/// How long a screen that was switched on has to light up.
const LIGHT_UP: Duration = Duration::from_secs(4);
/// Somebody who starts looking wakes the screen; while they go on looking it may go to sleep as it always does.
const NEW_LOOK: Duration = Duration::from_secs(10);

#[derive(Default)]
struct State {
    format: Option<Copied>,
    buffer_done: bool,
    ready: bool,
    failed: bool,
    /// Whether the screen is switched off (kept from picture to picture).
    off: bool,
}

macro_rules! ignore_events {
    ($($iface:ty),*) => {$(
        impl Dispatch<$iface, ()> for State {
            fn event(_: &mut Self, _: &$iface, _: <$iface as Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
        }
    )*};
}
ignore_events!(
    WlShm,
    WlShmPool,
    WlBuffer,
    WlOutput,
    ZwlrOutputPowerManagerV1,
    ZwlrScreencopyManagerV1
);

impl Dispatch<ZwlrOutputPowerV1, ()> for State {
    fn event(
        s: &mut Self,
        _: &ZwlrOutputPowerV1,
        e: zwlr_output_power_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let zwlr_output_power_v1::Event::Mode {
            mode: WEnum::Value(m),
        } = e
        {
            s.off = m == Mode::Off;
        }
    }
}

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

impl Dispatch<ZwlrScreencopyFrameV1, ()> for State {
    fn event(
        s: &mut Self,
        _: &ZwlrScreencopyFrameV1,
        e: zwlr_screencopy_frame_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use zwlr_screencopy_frame_v1::Event as E;
        match e {
            E::Buffer {
                format: WEnum::Value(f),
                width,
                height,
                stride,
            } => s.format = Some((f, width, height, stride)),
            E::BufferDone => s.buffer_done = true,
            E::Ready { .. } => s.ready = true,
            E::Failed => s.failed = true,
            _ => {}
        }
    }
}

/// The shared memory the compositor copies into, kept while the screen keeps its size.
struct Buffer {
    wl: WlBuffer,
    file: std::fs::File,
    size: (u32, u32, u32),
    format: wl_shm::Format,
}

/// A copy that came: the format of its pixels, its width, height and stride.
type Copied = (wl_shm::Format, u32, u32, u32);

struct Session {
    conn: Connection,
    queue: EventQueue<State>,
    qh: QueueHandle<State>,
    state: State,
    manager: ZwlrScreencopyManagerV1,
    output: WlOutput,
    shm: WlShm,
    buffer: Option<Buffer>,
    /// The switch of the screen, when the desktop lets it be used.
    power: Option<ZwlrOutputPowerV1>,
    looked: Option<Instant>,
}

/// The screen copy of one wlroots desktop.
pub struct WlrShot {
    session: Mutex<Session>,
    /// The person pressed something on it: a screen that is off is switched on at the next look.
    wake: AtomicBool,
}

fn failed(why: impl std::fmt::Display) -> Error {
    Error::Failed(format!("screencopy: {why}"))
}

/// The desktop ended (or dropped us): this connection never works again.
fn gone(why: impl std::fmt::Display) -> Error {
    Error::Gone(format!("screencopy: {why}"))
}

/// Whether somebody who looks now, having last looked at `before`, only starts to.
fn starts_looking(before: Option<Instant>, now: Instant) -> bool {
    before.is_none_or(|t| now.saturating_duration_since(t) > NEW_LOOK)
}

/// Connect to the desktop of this session when it offers a screen copy.
pub fn probe() -> Option<WlrShot> {
    probe_on(Connection::connect_to_env().ok()?)
}

/// The same for the Wayland socket `name` of the runtime folder `runtime` (found without the environment, #514).
pub fn probe_at(runtime: &std::path::Path, name: &str) -> Option<WlrShot> {
    let stream = std::os::unix::net::UnixStream::connect(runtime.join(name)).ok()?;
    probe_on(Connection::from_socket(stream).ok()?)
}

fn probe_on(conn: Connection) -> Option<WlrShot> {
    let (globals, queue) = registry_queue_init::<State>(&conn).ok()?;
    let qh = queue.handle();
    let manager = globals.bind(&qh, 1..=3, ()).ok()?;
    let output: WlOutput = globals.bind(&qh, 1..=4, ()).ok()?;
    let switches: Option<ZwlrOutputPowerManagerV1> = globals.bind(&qh, 1..=1, ()).ok();
    let power = switches.map(|m| m.get_output_power(&output, &qh, ()));
    let shm = globals.bind(&qh, 1..=1, ()).ok()?;
    Some(WlrShot {
        session: Mutex::new(Session {
            conn,
            queue,
            qh,
            state: State::default(),
            manager,
            output,
            shm,
            buffer: None,
            power,
            looked: None,
        }),
        wake: AtomicBool::new(false),
    })
}

impl Session {
    /// Read what the desktop says until `until` holds; `false` when it did not by `end`.
    fn wait(&mut self, end: Instant, until: impl Fn(&State) -> bool) -> Result<bool> {
        loop {
            self.queue.dispatch_pending(&mut self.state).map_err(gone)?;
            if until(&self.state) {
                return Ok(true);
            }
            self.conn.flush().map_err(gone)?;
            let Some(guard) = self.queue.prepare_read() else {
                continue;
            };
            let left = end.saturating_duration_since(Instant::now());
            let left = Timespec::try_from(left).map_err(failed)?;
            let fd = guard.connection_fd();
            match poll(&mut [PollFd::new(&fd, PollFlags::IN)], Some(&left)) {
                Ok(0) => return Ok(false),
                Ok(_) => {}
                Err(rustix::io::Errno::INTR) => continue,
                Err(e) => return Err(gone(e)),
            }
            match guard.read() {
                Ok(_) => {}
                Err(WaylandError::Io(e)) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(e) => return Err(gone(e)),
            }
        }
    }

    /// Shared memory for a picture of `size` (width, height, stride), the old one let go.
    fn buffer_for(&mut self, format: wl_shm::Format, size: (u32, u32, u32)) -> Result<()> {
        if self
            .buffer
            .as_ref()
            .is_some_and(|b| b.size == size && b.format == format)
        {
            return Ok(());
        }
        if let Some(old) = self.buffer.take() {
            old.wl.destroy();
        }
        let bytes = u64::from(size.1) * u64::from(size.2);
        let fd = rustix::fs::memfd_create("anybot-screen", rustix::fs::MemfdFlags::CLOEXEC)
            .map_err(failed)?;
        rustix::fs::ftruncate(&fd, bytes).map_err(failed)?;
        let to = |n: u32| i32::try_from(n).map_err(failed);
        let pool = self
            .shm
            .create_pool(fd.as_fd(), to(size.1 * size.2)?, &self.qh, ());
        let wl = pool.create_buffer(
            0,
            to(size.0)?,
            to(size.1)?,
            to(size.2)?,
            format,
            &self.qh,
            (),
        );
        pool.destroy();
        self.buffer = Some(Buffer {
            wl,
            file: std::fs::File::from(fd),
            size,
            format,
        });
        Ok(())
    }

    /// Copy the screen into the shared memory; `None` when it does not come by `end` or the desktop will not.
    fn copy(&mut self, end: Instant) -> Result<Option<Copied>> {
        self.state = State {
            off: self.state.off,
            ..State::default()
        };
        let frame = self.manager.capture_output(0, &self.output, &self.qh, ());
        let mut done = self.wait(end, |s| s.buffer_done || s.failed)? && !self.state.failed;
        if done {
            let (format, w, h, stride) =
                self.state.format.ok_or_else(|| failed("no shm format"))?;
            self.buffer_for(format, (w, h, stride))?;
            let buffer = self.buffer.as_ref().ok_or_else(|| failed("no buffer"))?;
            frame.copy(&buffer.wl);
            done = self.wait(end, |s| s.ready || s.failed)? && !self.state.failed;
        }
        // a copy that has not come yet is called off
        frame.destroy();
        Ok(self.state.format.filter(|_| done))
    }

    /// Switch the screen on; `false` when that cannot be done here.
    fn switch_on(&self) -> bool {
        if let Some(p) = &self.power {
            p.set_mode(Mode::On);
        }
        self.conn.flush().is_ok() && self.power.is_some()
    }

    /// The screen now. One that is switched off is switched on for somebody who only starts looking,
    /// or pressed something (`wake`).
    fn capture(&mut self, wake: bool) -> Result<Raw> {
        let now = Instant::now();
        let wake = starts_looking(self.looked.replace(now), now) || wake;
        let mut got = self.copy(now + COPY_WITHIN)?;
        if got.is_none() && self.state.off {
            if !wake || !self.switch_on() {
                return Err(Error::NotReady(NotReady::new("screen_asleep")));
            }
            let end = Instant::now() + LIGHT_UP;
            while got.is_none() && Instant::now() < end {
                std::thread::sleep(Duration::from_millis(50));
                got = self.copy(Instant::now() + COPY_WITHIN)?;
            }
            self.looked = Some(Instant::now());
        }
        let (format, w, h, stride) = got.ok_or_else(|| failed("no picture in time"))?;
        let buffer = self.buffer.as_ref().ok_or_else(|| failed("no buffer"))?;
        let mut raw = vec![0u8; (stride * h) as usize];
        buffer.file.read_exact_at(&mut raw, 0).map_err(failed)?;
        let blue_first = eight_bits(format, &mut raw)?;
        Ok(Raw {
            w,
            h,
            stride: stride as usize,
            blue_first,
            px: Arc::new(raw),
        })
    }
}

/// Make four bytes a pixel of a copy in `format`; whether blue comes first in them.
fn eight_bits(format: wl_shm::Format, raw: &mut [u8]) -> Result<bool> {
    use wl_shm::Format as F;
    // in memory the names are read from the end: Argb8888 is blue, green, red, alpha
    let ten = matches!(
        format,
        F::Argb2101010 | F::Xrgb2101010 | F::Abgr2101010 | F::Xbgr2101010
    );
    if ten {
        // a screen set to ten bits a colour: the upper eight of each
        for px in raw.as_chunks_mut::<4>().0 {
            let v = u32::from_le_bytes(*px);
            *px = [(v >> 2) as u8, (v >> 12) as u8, (v >> 22) as u8, 255];
        }
    }
    match format {
        F::Argb8888 | F::Xrgb8888 | F::Argb2101010 | F::Xrgb2101010 => Ok(true),
        F::Abgr8888 | F::Xbgr8888 | F::Abgr2101010 | F::Xbgr2101010 => Ok(false),
        _ => Err(failed(format!(
            "the screen's pixel format {format:?} is not handled"
        ))),
    }
}

impl WlrShot {
    fn capture(&self) -> Result<Raw> {
        let mut s = self
            .session
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        s.capture(self.wake.swap(false, Ordering::SeqCst))
    }
}

impl Shoot for WlrShot {
    fn name(&self) -> &'static str {
        "wlr-screencopy"
    }

    fn shoot(&self) -> Result<Frame> {
        self.capture()?
            .frame()
            .ok_or_else(|| failed("a short picture"))
    }

    fn look(&self, _wait: Duration) -> Result<Option<Raw>> {
        self.capture().map(Some)
    }

    fn wake(&self) {
        self.wake.store(true, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_somebody_who_starts_looking_wakes_the_screen() {
        let now = Instant::now();
        let before = |s| now.checked_sub(Duration::from_secs(s));
        assert!(starts_looking(None, now));
        assert!(starts_looking(before(11), now));
        assert!(!starts_looking(before(1), now) && !starts_looking(Some(now), now));
    }

    #[test]
    fn a_screen_of_ten_bits_a_colour_is_seen_like_one_of_eight() {
        use wl_shm::Format as F;
        // red 1023, green 512, blue 4
        let v: u32 = (1023 << 20) | (512 << 10) | 4;
        let mut px = v.to_le_bytes().to_vec();
        assert_eq!(eight_bits(F::Xrgb2101010, &mut px).ok(), Some(true));
        assert_eq!(px, [1, 128, 255, 255]);
        let mut eight = vec![1, 2, 3, 4];
        assert_eq!(eight_bits(F::Abgr8888, &mut eight).ok(), Some(false));
        assert_eq!(eight, [1, 2, 3, 4]);
        assert!(eight_bits(F::Rgb565, &mut eight).is_err());
    }
}
