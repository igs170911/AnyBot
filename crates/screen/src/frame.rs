//! A picture of the screen as pixels: painting black over it, cutting and
//! scaling it, and writing it as the PNG the model is given.

use std::io::Write;

use flate2::Compression;
use flate2::write::ZlibEncoder;

use crate::backend::Rect;

/// The longest side of a screenshot the model gets (FR-scr-1).
pub const LONG_EDGE: u32 = 1280;
/// A screenshot file stays under this many bytes.
pub const MAX_BYTES: usize = 1024 * 1024;
/// Quality of the JPEG copy of a screenshot (1 to 100).
pub const JPEG_QUALITY: u8 = 85;
/// The qualities tried after it for a picture that is still too big.
const COARSER: [u8; 3] = [70, 50, 30];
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

    /// The same picture at `w`×`h`: area-averaged when shrinking so thin text strokes stay readable,
    /// and bilinearly interpolated when enlarging.
    pub fn resized(&self, w: u32, h: u32) -> Self {
        let (w, h) = (w.max(1), h.max(1));
        if w == self.w && h == self.h {
            return self.clone();
        }
        if w <= self.w && h <= self.h {
            self.downsample(w, h)
        } else {
            self.bilinear(w, h)
        }
    }

    fn downsample(&self, w: u32, h: u32) -> Self {
        let mut rgba = Vec::with_capacity(w as usize * h as usize * 4);
        let sw = self.w as usize;
        for y in 0..h {
            let sy0 = (u64::from(y) * u64::from(self.h) / u64::from(h)) as usize;
            let sy1 = ((u64::from(y + 1) * u64::from(self.h)).div_ceil(u64::from(h)) as usize)
                .min(self.h as usize)
                .max(sy0 + 1);
            for x in 0..w {
                let sx0 = (u64::from(x) * u64::from(self.w) / u64::from(w)) as usize;
                let sx1 = ((u64::from(x + 1) * u64::from(self.w)).div_ceil(u64::from(w)) as usize)
                    .min(sw)
                    .max(sx0 + 1);
                let mut sum = [0u64; 4];
                let count = ((sy1 - sy0) * (sx1 - sx0)) as u64;
                for sy in sy0..sy1 {
                    let row = sy * sw;
                    for sx in sx0..sx1 {
                        let i = (row + sx) * 4;
                        for (s, &b) in sum.iter_mut().zip(&self.rgba[i..i + 4]) {
                            *s += u64::from(b);
                        }
                    }
                }
                rgba.extend_from_slice(&[
                    ((sum[0] + count / 2) / count) as u8,
                    ((sum[1] + count / 2) / count) as u8,
                    ((sum[2] + count / 2) / count) as u8,
                    ((sum[3] + count / 2) / count) as u8,
                ]);
            }
        }
        Self { w, h, rgba }
    }

    fn bilinear(&self, w: u32, h: u32) -> Self {
        let mut rgba = Vec::with_capacity(w as usize * h as usize * 4);
        let (sw, sh) = (self.w as usize, self.h as usize);
        let max_x = sw.saturating_sub(1);
        let max_y = sh.saturating_sub(1);
        for y in 0..h {
            let fy = (f64::from(y) + 0.5) * f64::from(self.h) / f64::from(h) - 0.5;
            let y0 = (fy.floor().max(0.0) as usize).min(max_y);
            let y1 = (y0 + 1).min(max_y);
            let wy = (fy - y0 as f64).clamp(0.0, 1.0);
            for x in 0..w {
                let fx = (f64::from(x) + 0.5) * f64::from(self.w) / f64::from(w) - 0.5;
                let x0 = (fx.floor().max(0.0) as usize).min(max_x);
                let x1 = (x0 + 1).min(max_x);
                let wx = (fx - x0 as f64).clamp(0.0, 1.0);
                let p =
                    |px: usize, py: usize, c: usize| f64::from(self.rgba[(py * sw + px) * 4 + c]);
                for c in 0..4 {
                    let top = p(x0, y0, c) * (1.0 - wx) + p(x1, y0, c) * wx;
                    let bot = p(x0, y1, c) * (1.0 - wx) + p(x1, y1, c) * wx;
                    rgba.push((top * (1.0 - wy) + bot * wy).round().clamp(0.0, 255.0) as u8);
                }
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

    /// Whether `other` is this picture, but for at most a blinking text cursor (`CARET_THIN`, `CARET_LONG`).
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
        self.to_jpeg_at(JPEG_QUALITY)
    }

    fn to_jpeg_at(&self, quality: u8) -> Option<Vec<u8>> {
        let (w, h) = (u16::try_from(self.w).ok()?, u16::try_from(self.h).ok()?);
        let mut out = Vec::new();
        let mut enc = jpeg_encoder::Encoder::new(&mut out, quality);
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

/// `frame` at the size the model gets, written as whichever of PNG and JPEG is smaller; one over [`MAX_BYTES`] is
/// written as a coarser JPEG before it is shrunk any further (the places in the element list are in this size); the second value is the file extension.
pub fn shown_small(frame: &Frame) -> (Vec<u8>, &'static str, u32, u32) {
    let (w, h, _) = fit(frame.w, frame.h);
    let first = if (w, h) == (frame.w, frame.h) {
        frame.clone()
    } else {
        frame.resized(w, h)
    };
    let (mut cur_w, mut cur_h) = (first.w, first.h);
    loop {
        let shot = if (cur_w, cur_h) == (first.w, first.h) {
            first.clone()
        } else {
            first.resized(cur_w, cur_h)
        };
        let (png, jpeg) = std::thread::scope(|scope| {
            let j = scope.spawn(|| shot.to_jpeg());
            (shot.to_png(), j.join().ok().flatten())
        });
        let (bytes, ext) = match jpeg {
            Some(j) if j.len() < png.len() => (j, "jpg"),
            _ => (png, "png"),
        };
        if bytes.len() <= MAX_BYTES || cur_w <= 64 {
            return (bytes, ext, shot.w, shot.h);
        }
        for quality in COARSER {
            if let Some(j) = shot.to_jpeg_at(quality).filter(|j| j.len() <= MAX_BYTES) {
                return (j, "jpg", shot.w, shot.h);
            }
        }
        (cur_w, cur_h) = (cur_w * 3 / 4, cur_h * 3 / 4);
    }
}

/// `shot` as the smaller of its PNG (given) and a JPEG of quality
/// [`JPEG_QUALITY`] with full colour resolution, so text edges stay clean.
pub fn smaller(shot: &Frame, png: Vec<u8>) -> (Vec<u8>, &'static str) {
    match shot.to_jpeg() {
        Some(jpeg) if jpeg.len() < png.len() => (jpeg, "jpg"),
        _ => (png, "png"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert!(small.len() < f.to_png().len());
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
    fn a_big_screen_is_shown_with_its_long_side_at_1280() {
        assert_eq!(fit(800, 600), (800, 600, 1.0));
        let (w, h, s) = fit(2560, 1440);
        assert_eq!((w, h), (1280, 720));
        assert!((s - 2.0).abs() < 1e-9);
        assert_eq!(fit(1000, 4000).1, 1280);
        let (bytes, _, w, _) = shown_small(&Frame::new(2560, 1440, [30, 30, 30, 255]));
        assert_eq!(w, 1280);
        assert!(bytes.len() < MAX_BYTES);
    }

    #[test]
    fn downsampling_averages_thin_strokes_instead_of_dropping_them() {
        // 1px black line on white background at odd column 1: nearest-neighbor at 2x shrink drops it completely
        let mut f = Frame::new(4, 2, [255, 255, 255, 255]);
        f.fill(r(1, 0, 1, 2), [0, 0, 0, 255]);
        let small = f.resized(2, 1);
        assert_eq!((small.w, small.h), (2, 1));
        // left pixel averages column 0 (white) and column 1 (black) -> ~128 grey, not lost
        assert!(small.rgba[0] < 160 && small.rgba[0] > 100);
        // right pixel averages columns 2 and 3 (both white) -> 255
        assert_eq!(small.rgba[4], 255);
    }

    #[test]
    fn the_png_has_its_header_and_a_checksummed_end() {
        let png = Frame::new(3, 2, [1, 2, 3, 255]).to_png();
        assert_eq!(&png[..8], &[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]);
        assert_eq!(&png[16..24], &[0, 0, 0, 3, 0, 0, 0, 2]);
        assert_eq!(&png[png.len() - 8..png.len() - 4], b"IEND");
    }

    #[test]
    fn a_noisy_picture_stays_under_one_megabyte() {
        let mut f = Frame::new(1280, 720, [0; 4]);
        let mut x: u32 = 12345;
        for b in &mut f.rgba {
            x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            *b = (x >> 24) as u8;
        }
        let (bytes, _, w, _) = shown_small(&f);
        assert!(bytes.len() <= MAX_BYTES);
        // the list's places are in the size of the picture: a picture hard to squeeze is coarser, not smaller
        assert_eq!(w, 1280);
    }
}
