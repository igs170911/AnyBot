//! Looking at an X11 desktop with `GetImage`, for the live view.

use x11rb::protocol::xproto::{ConnectionExt, ImageFormat};

use super::{X11, failed, gone, no_reply};
use crate::backend::Result;
use crate::frame::Frame;
use crate::shoot::{Shoot, rgba_of};

impl Shoot for X11 {
    fn name(&self) -> &'static str {
        "x11-getimage"
    }

    fn shoot(&self) -> Result<Frame> {
        // asked each time: the person may change the resolution, and a picture of the old size is refused
        let now = self
            .conn
            .get_geometry(self.root)
            .map_err(gone)?
            .reply()
            .map_err(no_reply)?;
        let (w, h) = (now.width, now.height);
        let image = self
            .conn
            .get_image(ImageFormat::Z_PIXMAP, self.root, 0, 0, w, h, !0)
            .map_err(gone)?
            .reply()
            .map_err(no_reply)?;
        // a 24-bit screen is sent as four bytes a pixel, blue first
        let stride = usize::from(w) * 4;
        let rgba = rgba_of(&image.data, (usize::from(w), usize::from(h)), stride, true)
            .ok_or_else(|| failed("a short picture"))?;
        Ok(Frame {
            w: u32::from(w),
            h: u32::from(h),
            rgba,
        })
    }
}
