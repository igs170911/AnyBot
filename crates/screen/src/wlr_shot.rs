//! Looking at a wlroots desktop (Hyprland, Sway…) with `zwlr_screencopy_manager_v1`: the compositor copies the
//! whole output into a shared memory file, which is read back with plain file reads (no mapping, no unsafe).

use std::os::fd::AsFd;
use std::os::unix::fs::FileExt;
use std::sync::Mutex;

use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_buffer::WlBuffer;
use wayland_client::protocol::wl_output::WlOutput;
use wayland_client::protocol::wl_registry::WlRegistry;
use wayland_client::protocol::wl_shm::{self, WlShm};
use wayland_client::protocol::wl_shm_pool::WlShmPool;
use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle, WEnum};
use wayland_protocols_wlr::screencopy::v1::client::{
    zwlr_screencopy_frame_v1::{self, ZwlrScreencopyFrameV1},
    zwlr_screencopy_manager_v1::ZwlrScreencopyManagerV1,
};

use crate::backend::{Error, Result};
use crate::frame::Frame;
use crate::shoot::{Shoot, rgba_of};

#[derive(Default)]
struct State {
    format: Option<(wl_shm::Format, u32, u32, u32)>,
    buffer_done: bool,
    ready: bool,
    failed: bool,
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
    ZwlrScreencopyManagerV1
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

struct Session {
    conn: Connection,
    queue: EventQueue<State>,
    qh: QueueHandle<State>,
    state: State,
    manager: ZwlrScreencopyManagerV1,
    output: WlOutput,
    shm: WlShm,
    buffer: Option<Buffer>,
}

/// The screen copy of one wlroots desktop.
pub struct WlrShot {
    session: Mutex<Session>,
}

fn failed(why: impl std::fmt::Display) -> Error {
    Error::Failed(format!("screencopy: {why}"))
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
    let output = globals.bind(&qh, 1..=4, ()).ok()?;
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
        }),
    })
}

impl Session {
    fn wait(&mut self, until: impl Fn(&State) -> bool) -> Result<()> {
        while !until(&self.state) {
            self.queue
                .blocking_dispatch(&mut self.state)
                .map_err(failed)?;
        }
        Ok(())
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

    fn capture(&mut self) -> Result<Frame> {
        self.state = State::default();
        let frame = self.manager.capture_output(0, &self.output, &self.qh, ());
        self.wait(|s| s.buffer_done)?;
        let (format, w, h, stride) = self.state.format.ok_or_else(|| failed("no shm format"))?;
        self.buffer_for(format, (w, h, stride))?;
        let buffer = self.buffer.as_ref().ok_or_else(|| failed("no buffer"))?;
        frame.copy(&buffer.wl);
        self.conn.flush().map_err(failed)?;
        self.wait(|s| s.ready || s.failed)?;
        frame.destroy();
        if self.state.failed {
            return Err(failed("the copy failed"));
        }
        let buffer = self.buffer.as_ref().ok_or_else(|| failed("no buffer"))?;
        let mut raw = vec![0u8; (stride * h) as usize];
        buffer.file.read_exact_at(&mut raw, 0).map_err(failed)?;
        // Argb8888 and Xrgb8888 are blue first in memory; the Abgr and Xbgr ones are red first
        let bgr = matches!(format, wl_shm::Format::Argb8888 | wl_shm::Format::Xrgb8888);
        let red_first = matches!(format, wl_shm::Format::Abgr8888 | wl_shm::Format::Xbgr8888);
        if !bgr && !red_first {
            return Err(failed(format!(
                "the screen's pixel format {format:?} is not handled"
            )));
        }
        let rgba = rgba_of(&raw, (w as usize, h as usize), stride as usize, bgr)
            .ok_or_else(|| failed("a short picture"))?;
        Ok(Frame { w, h, rgba })
    }
}

impl Shoot for WlrShot {
    fn name(&self) -> &'static str {
        "wlr-screencopy"
    }

    fn shoot(&self) -> Result<Frame> {
        let mut s = self
            .session
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        s.capture()
    }
}
