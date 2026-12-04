//! Looking at a Mac's screen with ScreenCaptureKit (through the `scap` crate) for the live view: one capture
//! session that stays open, the newest picture of it taken on every look. Without the Screen Recording permission it
//! fails quietly (no window pops up) and the driver's screenshot, which says why, is used instead.

use std::sync::Mutex;

use scap::capturer::{Capturer, Options};
use scap::frame::{Frame as Scap, FrameType};

use crate::backend::{Error, Result};
use crate::frame::Frame;
use crate::shoot::{Shoot, rgba_of};

/// The ScreenCaptureKit capture of this Mac.
pub struct MacShot {
    capturer: Mutex<Option<Capturer>>,
}

fn failed(why: impl std::fmt::Display) -> Error {
    Error::Failed(format!("screencapturekit: {why}"))
}

/// A capture, when this Mac can do one at all (whether the permission is given is found out when it is used).
pub fn probe() -> Option<MacShot> {
    scap::is_supported().then(|| MacShot {
        capturer: Mutex::new(None),
    })
}

fn open() -> Result<Capturer> {
    if !scap::has_permission() {
        return Err(failed("no Screen Recording permission"));
    }
    let options = Options {
        fps: 30,
        show_cursor: false,
        output_type: FrameType::BGRAFrame,
        ..Options::default()
    };
    let mut capturer = Capturer::build(options).map_err(failed)?;
    capturer.start_capture();
    Ok(capturer)
}

impl Shoot for MacShot {
    fn name(&self) -> &'static str {
        "screencapturekit"
    }

    fn shoot(&self) -> Result<Frame> {
        let mut held = self
            .capturer
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if held.is_none() {
            *held = Some(open()?);
        }
        let capturer = held.as_mut().ok_or_else(|| failed("no capture"))?;
        let got = capturer.get_next_frame();
        let Ok(Scap::BGRA(f)) = got else {
            // a capture that broke is opened again on the next look
            *held = None;
            return Err(failed("the capture gave no picture"));
        };
        let (w, h) = (
            usize::try_from(f.width).map_err(failed)?,
            usize::try_from(f.height).map_err(failed)?,
        );
        let rgba =
            rgba_of(&f.data, (w, h), w * 4, true).ok_or_else(|| failed("a short picture"))?;
        Ok(Frame {
            w: f.width.unsigned_abs(),
            h: f.height.unsigned_abs(),
            rgba,
        })
    }
}
