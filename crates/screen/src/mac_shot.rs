//! Looking at a Mac's screen with ScreenCaptureKit (through the `scap` crate) for the live view: one capture
//! session that stays open, read by a thread of its own that keeps only the newest picture, so a look is the screen
//! as it is now (not a queue of older pictures) and a still screen keeps its last picture: ScreenCaptureKit sends an
//! empty "nothing changed" picture then, which must never be shown (the view went black between pictures). Without
//! the Screen Recording permission it fails quietly (no window pops up) and the driver's screenshot, which says
//! why, is used instead.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use scap::capturer::{Capturer, Options};
use scap::frame::{BGRAFrame, Frame as Scap, FrameType};

use crate::backend::{Error, Result};
use crate::frame::Frame;
use crate::shoot::{Raw, Shoot};

/// Pictures a second the capture makes: as many as the live view sends.
const FPS: u32 = 60;
/// How long a fresh capture gets to give its first picture.
const FIRST_WAIT: Duration = Duration::from_secs(2);

/// The newest picture and whether the thread that reads the capture is running.
#[derive(Default)]
struct Latest {
    frame: Mutex<Option<BGRAFrame>>,
    running: AtomicBool,
}

/// The ScreenCaptureKit capture of this Mac.
pub struct MacShot {
    latest: Arc<Latest>,
    /// Starting the capture happens once at a time.
    starting: Mutex<()>,
}

fn failed(why: impl std::fmt::Display) -> Error {
    Error::Failed(format!("screencapturekit: {why}"))
}

/// A capture, when this Mac can do one at all (whether the permission is given is found out when it is used).
pub fn probe() -> Option<MacShot> {
    scap::is_supported().then(|| MacShot {
        latest: Arc::new(Latest::default()),
        starting: Mutex::new(()),
    })
}

fn open() -> Result<Capturer> {
    if !scap::has_permission() {
        return Err(failed("no Screen Recording permission"));
    }
    let options = Options {
        fps: FPS,
        show_cursor: false,
        output_type: FrameType::BGRAFrame,
        ..Options::default()
    };
    let mut capturer = Capturer::build(options).map_err(failed)?;
    capturer.start_capture();
    Ok(capturer)
}

/// A real picture, not the empty one that says nothing changed.
fn picture(got: Scap) -> Option<BGRAFrame> {
    match got {
        Scap::BGRA(f) if f.width > 0 && f.height > 0 && !f.data.is_empty() => Some(f),
        _ => None,
    }
}

/// Read the capture until it ends, keeping only the newest picture; then the next look opens it again.
fn read(capturer: &Capturer, latest: &Latest) {
    while let Ok(got) = capturer.get_next_frame() {
        if let Some(f) = picture(got) {
            *latest.frame.lock().unwrap_or_else(PoisonError::into_inner) = Some(f);
        }
    }
    *latest.frame.lock().unwrap_or_else(PoisonError::into_inner) = None;
    latest.running.store(false, Ordering::Release);
}

impl MacShot {
    /// The thread that reads the capture, started when it is not running.
    fn ensure_running(&self) -> Result<()> {
        let _one = self.starting.lock().unwrap_or_else(PoisonError::into_inner);
        if self.latest.running.load(Ordering::Acquire) {
            return Ok(());
        }
        // the capture is made and read on its own thread (it stays there); the thread says whether it opened
        let (told, opened) = std::sync::mpsc::channel();
        let latest = self.latest.clone();
        std::thread::Builder::new()
            .name("mac-capture".to_owned())
            .spawn(move || match open() {
                Ok(capturer) => {
                    latest.running.store(true, Ordering::Release);
                    let _ = told.send(Ok(()));
                    read(&capturer, &latest);
                }
                Err(e) => {
                    let _ = told.send(Err(e));
                }
            })
            .map_err(failed)?;
        opened
            .recv()
            .map_err(|_| failed("the capture thread ended"))?
    }

    /// The newest picture, waiting a moment for the first one of a fresh capture.
    fn newest(&self) -> Result<Raw> {
        let until = Instant::now() + FIRST_WAIT;
        loop {
            {
                let held = self
                    .latest
                    .frame
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner);
                if let Some(f) = held.as_ref() {
                    return copied(f);
                }
            }
            if Instant::now() >= until || !self.latest.running.load(Ordering::Acquire) {
                return Err(failed("the capture gave no picture"));
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

fn copied(f: &BGRAFrame) -> Result<Raw> {
    let w = usize::try_from(f.width).map_err(failed)?;
    Ok(Raw {
        w: f.width.unsigned_abs(),
        h: f.height.unsigned_abs(),
        stride: w * 4,
        blue_first: true,
        px: Arc::new(f.data.clone()),
    })
}

impl Shoot for MacShot {
    fn name(&self) -> &'static str {
        "screencapturekit"
    }

    fn shoot(&self) -> Result<Frame> {
        self.look(Duration::ZERO)?
            .and_then(|r| r.frame())
            .ok_or_else(|| failed("a short picture"))
    }

    fn look(&self, _wait: Duration) -> Result<Option<Raw>> {
        self.ensure_running()?;
        self.newest().map(Some)
    }
}
