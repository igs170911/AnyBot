//! Looking at this computer's screen quickly and without the driver, for the live view (FR-scr-14):
//! the compositor's own screen copy on Wayland, `GetImage` on X11, ScreenCaptureKit on a Mac.

use std::sync::Arc;
use std::time::Duration;

use crate::backend::Result;
use crate::frame::Frame;

/// The screen's pixels as they were copied from it, for the live view: turning them around costs time it does not have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Raw {
    pub w: u32,
    pub h: u32,
    /// Bytes from the start of one row to the start of the next.
    pub stride: usize,
    /// Four bytes a pixel, blue first (Wayland's `Argb8888`/`Xrgb8888`, X11, a Mac) or red first.
    pub blue_first: bool,
    /// Shared, so that who copied them can use the memory again once nobody else looks at them.
    pub px: Arc<Vec<u8>>,
}

impl From<Frame> for Raw {
    fn from(f: Frame) -> Self {
        Self {
            w: f.w,
            h: f.h,
            stride: f.w as usize * 4,
            blue_first: false,
            px: Arc::new(f.rgba),
        }
    }
}

impl Raw {
    /// The same as a picture; `None` when the rows are shorter than the size says.
    pub fn frame(&self) -> Option<Frame> {
        let size = (self.w as usize, self.h as usize);
        rgba_of(&self.px, size, self.stride, self.blue_first).map(|rgba| Frame {
            w: self.w,
            h: self.h,
            rgba,
        })
    }
}

/// One way of taking a picture of the whole screen; it blocks until the picture is there.
pub trait Shoot: Send + Sync {
    /// Which way this is, for the logs.
    fn name(&self) -> &'static str;
    /// The screen now.
    fn shoot(&self) -> Result<Frame>;
    /// The same for the live view, as it was copied: with no `wait` the screen of now, else the screen as soon as it
    /// changed since the last look, or `None` when it did not within `wait`. One that cannot tell gives it at once.
    fn look(&self, _wait: Duration) -> Result<Option<Raw>> {
        self.shoot().map(|f| Some(f.into()))
    }
    /// How far apart the driver's screenshots that cover for this look in the live view must be: a desktop may keep
    /// memory for every one of them (INV-live-12).
    fn apart(&self) -> Duration {
        Duration::ZERO
    }
    /// Switch the screen on when it sleeps (the person pressed something on it).
    fn wake(&self) {}
}

/// The bytes of a picture in one of the 32-bit formats a screen copy comes in, as red, green, blue, alpha.
/// `bgr_order` is whether the bytes in memory are blue first (Wayland's `Argb8888`/`Xrgb8888`, X11, a Mac).
/// `None` when the rows are shorter than the size says.
pub fn rgba_of(
    raw: &[u8],
    (w, h): (usize, usize),
    stride: usize,
    bgr_order: bool,
) -> Option<Vec<u8>> {
    if stride < w * 4 || raw.len() < stride * h.saturating_sub(1) + w * 4 {
        return None;
    }
    let mut out = Vec::with_capacity(w * h * 4);
    for row in raw.chunks(stride).take(h) {
        for px in row[..w * 4].as_chunks::<4>().0 {
            let [a, b, c, _] = *px;
            out.extend_from_slice(&if bgr_order {
                [c, b, a, 255]
            } else {
                [a, b, c, 255]
            });
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_are_read_by_their_stride_and_blue_first_bytes_are_turned_around() {
        // 2x2 pixels, a stride of 12 (4 bytes of padding per row)
        let raw = [
            1, 2, 3, 0, 4, 5, 6, 0, 9, 9, 9, 9, //
            7, 8, 9, 0, 10, 11, 12, 0, 9, 9, 9, 9,
        ];
        let bgr = rgba_of(&raw, (2, 2), 12, true);
        assert_eq!(
            bgr,
            Some(vec![
                3, 2, 1, 255, 6, 5, 4, 255, 9, 8, 7, 255, 12, 11, 10, 255
            ])
        );
        let rgb = rgba_of(&raw, (2, 2), 12, false);
        assert_eq!(rgb.map(|v| v[..4].to_vec()), Some(vec![1, 2, 3, 255]));
        assert_eq!(rgba_of(&raw[..10], (2, 2), 12, true), None);
        assert_eq!(rgba_of(&raw, (4, 2), 12, true), None);
        let copied = Raw {
            w: 2,
            h: 2,
            stride: 12,
            blue_first: true,
            px: Arc::new(raw.to_vec()),
        };
        let f = copied.frame().unwrap();
        assert_eq!(Some(&f.rgba), rgba_of(&raw, (2, 2), 12, true).as_ref());
        assert_eq!(Raw::from(f.clone()).frame(), Some(f));
    }
}
