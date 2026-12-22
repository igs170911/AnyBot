//! Looking at an X11 desktop with `GetImage`, for the live view. The DAMAGE extension says when something was drawn, so
//! a change is looked at the moment it is there and a still desktop is not copied over and over.

use std::sync::PoisonError;
use std::time::{Duration, Instant};

use x11rb::NONE;
use x11rb::connection::{Connection, RequestConnection};
use x11rb::protocol::Event;
use x11rb::protocol::damage::{self, ConnectionExt as _, ReportLevel};
use x11rb::protocol::xproto::{ConnectionExt, ImageFormat};
use x11rb::rust_connection::RustConnection;

use super::shm::Shared;
use super::{X11, failed, gone, no_reply};
use crate::backend::Result;
use crate::frame::Frame;
use crate::shoot::{Raw, Shoot};

/// How often it is asked whether something was drawn.
const TICK: Duration = Duration::from_millis(2);
/// A desktop that says nothing was drawn is looked at this often all the same: some drivers draw without saying so.
const DOUBT: Duration = Duration::from_millis(500);

/// What is known of the drawing on the desktop.
#[derive(Default)]
pub(super) struct Drawn {
    asked: bool,
    /// The server's record of it; `None` when it keeps none, or was caught not telling.
    id: Option<damage::Damage>,
    /// Something was drawn since the last look.
    dirty: bool,
    shared: Shared,
    /// When a silent desktop was last looked at, and what it looked like.
    doubted: Option<(Instant, u64)>,
}

impl Drawn {
    /// A look at a desktop that said nothing gave a picture that sums up to `sum`. One that changed without a word
    /// is not asked again.
    fn check(&mut self, sum: u64, now: Instant) {
        if self.doubted.is_some_and(|(_, was)| was != sum) {
            eprintln!("this X11 desktop does not say when it draws: it is looked at all the time");
            self.id = None;
        }
        self.doubted = Some((now, sum));
    }
}

/// Start a record of what is drawn on the whole desktop.
fn record(conn: &RustConnection, root: u32) -> Option<damage::Damage> {
    conn.extension_information(damage::X11_EXTENSION_NAME)
        .ok()??;
    conn.damage_query_version(1, 1).ok()?.reply().ok()?;
    let id = conn.generate_id().ok()?;
    conn.damage_create(id, root, ReportLevel::NON_EMPTY)
        .ok()?
        .check()
        .ok()?;
    Some(id)
}

/// A number two pictures share only when they are the same (or by a chance too small to matter here).
fn sum(px: &[u8]) -> u64 {
    px.as_chunks::<8>().0.iter().fold(0, |h: u64, c| {
        (h.rotate_left(5) ^ u64::from_le_bytes(*c)).wrapping_mul(0x517c_c1b7_2722_0a95)
    })
}

impl X11 {
    /// The desktop now, as the server gives it, through `shared` when it can.
    fn copy(&self, shared: &mut Shared) -> Result<Raw> {
        // asked each time: the person may change the resolution, and a picture of the old size is refused
        let now = self
            .conn
            .get_geometry(self.root)
            .map_err(gone)?
            .reply()
            .map_err(no_reply)?;
        let (w, h) = (now.width, now.height);
        let px = match shared.copy(&self.conn, self.root, (w, h)) {
            Some(px) => px,
            None => self
                .conn
                .get_image(ImageFormat::Z_PIXMAP, self.root, 0, 0, w, h, !0)
                .map_err(gone)?
                .reply()
                .map_err(no_reply)?
                .data
                .into(),
        };
        // a 24-bit screen is sent as four bytes a pixel, blue first
        Ok(Raw {
            w: u32::from(w),
            h: u32::from(h),
            stride: usize::from(w) * 4,
            blue_first: true,
            px,
        })
    }

    /// Read what the server said; whether something was drawn since the last look.
    fn drawn(&self, d: &mut Drawn) -> Result<bool> {
        while let Some(e) = self.conn.poll_for_event().map_err(gone)? {
            d.dirty |= matches!(e, Event::DamageNotify(_));
        }
        Ok(d.dirty)
    }
}

impl Shoot for X11 {
    fn name(&self) -> &'static str {
        "x11-getimage"
    }

    fn shoot(&self) -> Result<Frame> {
        // one picture now and then is not worth waiting for the live view's turn
        self.copy(&mut Shared::None)?
            .frame()
            .ok_or_else(|| failed("a short picture"))
    }

    fn look(&self, wait: Duration) -> Result<Option<Raw>> {
        let mut d = self.drawn.lock().unwrap_or_else(PoisonError::into_inner);
        if !std::mem::replace(&mut d.asked, true) {
            d.id = record(&self.conn, self.root);
        }
        let Some(id) = d.id.filter(|_| !wait.is_zero()) else {
            return self.copy(&mut d.shared).map(Some);
        };
        let end = Instant::now() + wait;
        while !self.drawn(&mut d)? {
            let now = Instant::now();
            if d.doubted.is_none_or(|(at, _)| now - at >= DOUBT) {
                let raw = self.copy(&mut d.shared)?;
                if !self.drawn(&mut d)? {
                    d.check(sum(&raw.px), now);
                    return Ok(Some(raw));
                }
            } else if now >= end {
                return Ok(None);
            } else {
                std::thread::sleep(TICK);
            }
        }
        // forgotten before the look, so what is drawn during it is told again
        self.conn.damage_subtract(id, NONE, NONE).map_err(gone)?;
        d.dirty = false;
        d.doubted = None;
        self.copy(&mut d.shared).map(Some)
    }
}

#[cfg(test)]
mod tests {
    use x11rb::protocol::xproto::ChangeWindowAttributesAux;

    use super::super::watch::tests::own_server;
    use super::*;

    #[test]
    fn a_desktop_that_draws_without_a_word_is_not_trusted_to_tell() {
        let mut d = Drawn {
            id: Some(7),
            ..Drawn::default()
        };
        let now = Instant::now();
        let (a, mut b) = (vec![5u8; 64], vec![5u8; 64]);
        d.check(sum(&a), now);
        d.check(sum(&b), now);
        assert_eq!(d.id, Some(7), "a still desktop is believed");
        b[40] = 6;
        d.check(sum(&b), now);
        assert_eq!(d.id, None);
    }

    #[test]
    #[ignore = "starts its own Xvfb; make check-all"]
    fn real_xvfb_a_change_is_seen_the_moment_it_is_there_and_a_still_desktop_gives_nothing() {
        let (_server, x) = own_server(84);
        let long = Duration::from_secs(5);
        let first = x.look(Duration::ZERO).unwrap().unwrap();
        // the desktop as it was made counts as drawn once
        while x.look(Duration::from_millis(1)).unwrap().is_some() {}
        assert!(x.look(Duration::from_millis(20)).unwrap().is_none());
        std::thread::scope(|s| {
            s.spawn(|| {
                std::thread::sleep(Duration::from_millis(100));
                let paint = ChangeWindowAttributesAux::new().background_pixel(0x0012_3456);
                x.conn.change_window_attributes(x.root, &paint).unwrap();
                x.conn.clear_area(false, x.root, 0, 0, 0, 0).unwrap();
                x.conn.flush().unwrap();
            });
            let began = Instant::now();
            let changed = x.look(long).unwrap().unwrap();
            assert!(
                began.elapsed() < Duration::from_millis(450),
                "it was noticed late"
            );
            assert_ne!(changed, first);
            assert_eq!(changed.px[..3], [0x56, 0x34, 0x12]);
        });
    }
}
