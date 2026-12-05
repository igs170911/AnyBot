//! A picture of the screen as pixels: painting black over it, cutting and
//! scaling it, and writing it as the PNG the model is given.

use std::io::Write;

use flate2::Compression;
use flate2::write::ZlibEncoder;

use crate::backend::Rect;

/// The longest side of a screenshot the model gets (FR-scr-1).
pub const LONG_EDGE: u32 = 1024;
/// A screenshot file stays under this many bytes.
pub const MAX_BYTES: usize = 1024 * 1024;
/// Quality of the JPEG copy of a screenshot (1 to 100).
pub const JPEG_QUALITY: u8 = 85;
/// A blinking text cursor: pixels that changed only inside a box this thin and no longer than [`CARET_LONG`] are not a
/// change of the screen (#538: a caret blinks twice a second, and the elements read meanwhile are still true).
pub const CARET_THIN: usize = 6;
/// The longest a blinking text cursor is, in pixels of the quick picture.
pub const CARET_LONG: usize = 64;

/// Pixels, four bytes each (red, green, blue, alpha), row by row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

impl Frame {
    /// A picture of one colour.
    pub fn new(w: u32, h: u32, color: [u8; 4]) -> Self {
        let n = w as usize * h as usize;
        Self {
            w,
            h,
            rgba: color.iter().copied().cycle().take(n * 4).collect(),
        }
    }

    /// Paint `r` (clamped to the picture) in `color`.
    pub fn fill(&mut self, r: Rect, color: [u8; 4]) {
        let Some((x0, y0, x1, y1)) = self.clamp(r) else {
            return;
        };
        for y in y0..y1 {
            for x in x0..x1 {
                let i = (y * self.w as usize + x) * 4;
                self.rgba[i..i + 4].copy_from_slice(&color);
            }
        }
    }

    fn clamp(&self, r: Rect) -> Option<(usize, usize, usize, usize)> {
        let x0 = r.x.max(0);
        let y0 = r.y.max(0);
        let x1 = r.x.saturating_add(r.w).min(i32::try_from(self.w).ok()?);
        let y1 = r.y.saturating_add(r.h).min(i32::try_from(self.h).ok()?);
        (x1 > x0 && y1 > y0).then_some((x0 as usize, y0 as usize, x1 as usize, y1 as usize))
    }

    /// The part inside `r`, or `None` when nothing of it is on the picture.
    pub fn crop(&self, r: Rect) -> Option<Self> {
        let (x0, y0, x1, y1) = self.clamp(r)?;
        let (w, h) = (x1 - x0, y1 - y0);
        let mut rgba = Vec::with_capacity(w * h * 4);
        for y in y0..y1 {
            let from = (y * self.w as usize + x0) * 4;
            rgba.extend_from_slice(&self.rgba[from..from + w * 4]);
        }
        Some(Self {
            w: w as u32,
            h: h as u32,
            rgba,
        })
    }

    /// The same picture at `w`×`h`, each new pixel taken from the nearest old one.
    pub fn resized(&self, w: u32, h: u32) -> Self {
        let (w, h) = (w.max(1), h.max(1));
        let mut rgba = Vec::with_capacity(w as usize * h as usize * 4);
        for y in 0..h {
            let sy = (u64::from(y) * u64::from(self.h) / u64::from(h)) as usize;
            for x in 0..w {
                let sx = (u64::from(x) * u64::from(self.w) / u64::from(w)) as usize;
                let i = (sy * self.w as usize + sx) * 4;
                rgba.extend_from_slice(&self.rgba[i..i + 4]);
            }
        }
        Self { w, h, rgba }
    }

    /// A number that is the same for the same pixels.
    pub fn fingerprint(&self) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for b in self
            .w
            .to_le_bytes()
            .iter()
            .chain(&self.h.to_le_bytes())
            .chain(&self.rgba)
        {
            h ^= u64::from(*b);
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
        h
    }

    /// Whether `other` is this picture, but for at most a blinking text cursor ([`CARET_THIN`], [`CARET_LONG`]).
    pub fn nearly(&self, other: &Self) -> bool {
        self.nearly_in(other, None)
    }

    /// The same, looking only inside `within` (a window: what goes on in other windows, a terminal printing or a clock,
    /// says nothing about it, #538); the whole picture when `None`.
    pub fn nearly_in(&self, other: &Self, within: Option<Rect>) -> bool {
        if (self.w, self.h) != (other.w, other.h) || self.rgba.len() != other.rgba.len() {
            return false;
        }
        let whole = (0, 0, self.w as usize, self.h as usize);
        let Some((left, top, right, bottom)) = within.map_or(Some(whole), |r| self.clamp(r)) else {
            return true;
        };
        let row = self.w as usize * 4;
        let (mut x0, mut x1, mut y0) = (usize::MAX, 0, usize::MAX);
        for y in top..bottom {
            let (a, b) = (
                &self.rgba[y * row + left * 4..y * row + right * 4],
                &other.rgba[y * row + left * 4..y * row + right * 4],
            );
            if a == b {
                continue;
            }
            let differs = |i: &usize| a[i * 4..i * 4 + 4] != b[i * 4..i * 4 + 4];
            let first = (0..right - left).find(differs).unwrap_or(0);
            let last = (0..right - left).rev().find(differs).unwrap_or(first);
            (x0, x1, y0) = (x0.min(first), x1.max(last), y0.min(y));
            let (w, h) = (x1 - x0 + 1, y - y0 + 1);
            if w.min(h) > CARET_THIN || w.max(h) > CARET_LONG {
                return false;
            }
        }
        true
    }

    /// This picture as a JPEG (no colour subsampling); `None` if a side is over 65535.
    pub fn to_jpeg(&self) -> Option<Vec<u8>> {
        let (w, h) = (u16::try_from(self.w).ok()?, u16::try_from(self.h).ok()?);
        let mut out = Vec::new();
        let mut enc = jpeg_encoder::Encoder::new(&mut out, JPEG_QUALITY);
        enc.set_sampling_factor(jpeg_encoder::SamplingFactor::F_1_1);
        enc.encode(&self.rgba, w, h, jpeg_encoder::ColorType::Rgba)
            .ok()?;
        Some(out)
    }

    /// This picture as a PNG.
    pub fn to_png(&self) -> Vec<u8> {
        let stride = self.w as usize * 4;
        let mut raw = Vec::with_capacity((stride + 1) * self.h as usize);
        for row in self.rgba.chunks(stride.max(1)) {
            raw.push(0);
            raw.extend_from_slice(row);
        }
        let mut z = ZlibEncoder::new(Vec::new(), Compression::fast());
        // writing into memory cannot fail
        let _ = z.write_all(&raw);
        let data = z.finish().unwrap_or_default();
        let mut out = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
        let mut head = Vec::with_capacity(13);
        head.extend_from_slice(&self.w.to_be_bytes());
        head.extend_from_slice(&self.h.to_be_bytes());
        head.extend_from_slice(&[8, 6, 0, 0, 0]);
        chunk(&mut out, b"IHDR", &head);
        chunk(&mut out, b"IDAT", &data);
        chunk(&mut out, b"IEND", &[]);
        out
    }
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&u32::try_from(data.len()).unwrap_or(u32::MAX).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let mut crc = flate2::Crc::new();
    crc.update(kind);
    crc.update(data);
    out.extend_from_slice(&crc.sum().to_be_bytes());
}

/// The size a screen of `w`×`h` is shown at, and how many screen pixels one shown pixel is (FR-scr-1).
pub fn fit(w: u32, h: u32) -> (u32, u32, f64) {
    let long = w.max(h).max(1);
    if long <= LONG_EDGE {
        return (w.max(1), h.max(1), 1.0);
    }
    let scale = f64::from(long) / f64::from(LONG_EDGE);
    let shrink = |n: u32| ((f64::from(n) / scale).round() as u32).max(1);
    (shrink(w), shrink(h), scale)
}

/// `frame` at the size the model gets (shrunk until the file is small enough), written as whichever of PNG and JPEG is smaller; the second
/// value is the file extension. Keeps the chat's copy of a screenshot small.
pub fn shown_small(frame: &Frame) -> (Vec<u8>, &'static str, u32, u32) {
    // the JPEG of the first size is made beside the PNGs: each takes tens of milliseconds, and a picture that has to
    // shrink for the PNG is rare (#538)
    let (w, h, _) = fit(frame.w, frame.h);
    let first = if (w, h) == (frame.w, frame.h) {
        frame.clone()
    } else {
        frame.resized(w, h)
    };
    let (shot, png, jpeg) = std::thread::scope(|scope| {
        let jpeg = scope.spawn(|| first.to_jpeg());
        let (shot, png) = shrunk(&first);
        (shot, png, jpeg.join().ok().flatten())
    });
    let jpeg = if (shot.w, shot.h) == (w, h) {
        jpeg
    } else {
        shot.to_jpeg()
    };
    let (bytes, ext) = match jpeg {
        Some(j) if j.len() < png.len() => (j, "jpg"),
        _ => (png, "png"),
    };
    (bytes, ext, shot.w, shot.h)
}

/// `shot` as the smaller of its PNG (given) and a JPEG of quality
/// [`JPEG_QUALITY`] with full colour resolution, so text edges stay clean.
pub fn smaller(shot: &Frame, png: Vec<u8>) -> (Vec<u8>, &'static str) {
    match shot.to_jpeg() {
        Some(jpeg) if jpeg.len() < png.len() => (jpeg, "jpg"),
        _ => (png, "png"),
    }
}

/// `frame` (already at most [`LONG_EDGE`]) and its PNG, made smaller until the PNG is under [`MAX_BYTES`].
fn shrunk(frame: &Frame) -> (Frame, Vec<u8>) {
    let (mut w, mut h) = (frame.w, frame.h);
    loop {
        let shot = if (w, h) == (frame.w, frame.h) {
            frame.clone()
        } else {
            frame.resized(w, h)
        };
        let png = shot.to_png();
        if png.len() <= MAX_BYTES || w <= 64 {
            return (shot, png);
        }
        (w, h) = (w * 3 / 4, h * 3 / 4);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(frame: &Frame) -> (Vec<u8>, u32, u32) {
        let (w, h, _) = fit(frame.w, frame.h);
        let (shot, png) = shrunk(&frame.resized(w, h));
        let (small, _, sw, sh) = shown_small(frame);
        assert_eq!((sw, sh), (shot.w, shot.h));
        assert!(small.len() <= png.len());
        (png, shot.w, shot.h)
    }

    fn r(x: i32, y: i32, w: i32, h: i32) -> Rect {
        Rect { x, y, w, h }
    }

    #[test]
    fn a_screen_of_text_is_stored_as_the_smaller_of_png_and_jpeg() {
        // noisy pixels: PNG cannot squeeze them, a JPEG can
        let mut f = Frame::new(320, 200, [255; 4]);
        let mut x: u32 = 12345;
        for px in f.rgba.chunks_mut(4) {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            let v = (x % 40) as u8 + 100;
            px.copy_from_slice(&[v, 255 - v, v / 2, 255]);
        }
        let (small, ext, w, h) = shown_small(&f);
        assert_eq!((w, h), (320, 200));
        assert_eq!(ext, "jpg");
        assert_eq!(&small[..2], &[0xff, 0xd8]);
        assert!(small.len() < shown(&f).0.len());
    }

    #[test]
    fn painting_stays_inside_the_picture() {
        let mut f = Frame::new(4, 4, [255; 4]);
        f.fill(r(-2, -2, 4, 4), [0, 0, 0, 255]);
        assert_eq!(&f.rgba[..4], &[0, 0, 0, 255]);
        assert_eq!(&f.rgba[(2 * 4 + 2) * 4..(2 * 4 + 2) * 4 + 4], &[255; 4]);
        f.fill(r(10, 10, 5, 5), [1; 4]);
        f.fill(r(0, 0, 0, 3), [1; 4]);
        assert_eq!(f.rgba.len(), 64);
    }

    #[test]
    fn a_crop_is_the_pixels_inside_and_nothing_when_outside() {
        let mut f = Frame::new(4, 4, [10; 4]);
        f.fill(r(1, 1, 2, 2), [99; 4]);
        let c = f.crop(r(1, 1, 5, 5)).unwrap_or_else(|| unreachable!());
        assert_eq!((c.w, c.h), (3, 3));
        assert_eq!(&c.rgba[..4], &[99; 4]);
        assert!(f.crop(r(8, 8, 2, 2)).is_none());
    }

    #[test]
    fn resizing_keeps_the_colours_and_the_fingerprint_follows_the_pixels() {
        let f = Frame::new(100, 50, [7, 8, 9, 255]);
        let s = f.resized(10, 5);
        assert_eq!((s.w, s.h), (10, 5));
        assert_eq!(&s.rgba[..4], &[7, 8, 9, 255]);
        let mut g = f.clone();
        assert_eq!(f.fingerprint(), g.fingerprint());
        g.fill(r(0, 0, 1, 1), [0; 4]);
        assert_ne!(f.fingerprint(), g.fingerprint());
    }

    #[test]
    fn a_blinking_cursor_is_nearly_the_same_picture_and_anything_bigger_is_not() {
        let f = Frame::new(200, 100, [255; 4]);
        assert!(f.nearly(&f.clone()));
        let mut caret = f.clone();
        caret.fill(r(50, 20, 2, 30), [0, 0, 0, 255]);
        assert!(f.nearly(&caret) && caret.nearly(&f));
        let mut wide = f.clone();
        wide.fill(r(50, 20, 10, 10), [0, 0, 0, 255]);
        assert!(!f.nearly(&wide));
        let mut long = f.clone();
        long.fill(r(50, 0, 2, 90), [0, 0, 0, 255]);
        assert!(!f.nearly(&long));
        // two carets far apart are a change of more than a caret
        let mut two = caret.clone();
        two.fill(r(150, 20, 2, 30), [0, 0, 0, 255]);
        assert!(!f.nearly(&two));
        assert!(!f.nearly(&Frame::new(100, 100, [255; 4])));
        // only the window looked at counts
        let window = r(100, 0, 100, 100);
        assert!(f.nearly_in(&wide, Some(window)));
        assert!(!wide.nearly_in(&f, Some(r(40, 0, 60, 100))));
        assert!(f.nearly_in(&wide, Some(r(500, 500, 10, 10))));
    }

    // FR-scr-1
    #[test]
    fn a_big_screen_is_shown_with_its_long_side_at_1024() {
        assert_eq!(fit(800, 600), (800, 600, 1.0));
        let (w, h, s) = fit(2560, 1440);
        assert_eq!((w, h), (1024, 576));
        assert!((s - 2.5).abs() < 1e-9);
        assert_eq!(fit(1000, 4000).1, 1024);
        let (png, w, _) = shown(&Frame::new(2560, 1440, [30, 30, 30, 255]));
        assert_eq!(w, 1024);
        assert!(png.len() < MAX_BYTES);
    }

    #[test]
    fn the_png_has_its_header_and_a_checksummed_end() {
        let png = Frame::new(3, 2, [1, 2, 3, 255]).to_png();
        assert_eq!(&png[..8], &[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]);
        assert_eq!(&png[16..24], &[0, 0, 0, 3, 0, 0, 0, 2]);
        assert_eq!(&png[png.len() - 8..png.len() - 4], b"IEND");
    }

    #[test]
    fn a_picture_too_heavy_for_one_megabyte_is_shrunk_until_it_fits() {
        // noise does not compress: 1024x768 of it is over the limit at full size
        let mut f = Frame::new(1024, 768, [0; 4]);
        let mut x: u32 = 12345;
        for b in &mut f.rgba {
            x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            *b = (x >> 24) as u8;
        }
        let (png, w, _) = shown(&f);
        assert!(png.len() <= MAX_BYTES);
        assert!(w < 1024);
    }
}
