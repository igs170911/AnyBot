//! A screen's pixels to the I420 planes an H.264 encoder takes, shrinking a big screen by averaging
//! (not by picking the nearest pixel, which makes text jagged).

use std::sync::Arc;

/// A picture as three planes: full-size luma and half-size blue and red chroma.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct I420 {
    pub w: usize,
    pub h: usize,
    pub y: Vec<u8>,
    pub u: Vec<u8>,
    pub v: Vec<u8>,
}

impl I420 {
    /// A black picture of `w`×`h` (both even).
    pub fn new(w: usize, h: usize) -> Self {
        Self {
            w,
            h,
            y: vec![16; w * h],
            u: vec![128; w * h / 4],
            v: vec![128; w * h / 4],
        }
    }
}

/// The size to encode a `sw`×`sh` screen at: no wider than `max_w`, both sides even.
pub fn fit(sw: usize, sh: usize, max_w: usize) -> (usize, usize) {
    let (sw, sh) = (sw.max(2), sh.max(2));
    let w = sw.min(max_w.max(2));
    let h = sh * w / sw;
    ((w & !1).max(2), (h & !1).max(2))
}

/// The pixels of a screen as they were copied from it: four bytes each, row by row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Raster {
    pub w: u32,
    pub h: u32,
    /// Bytes from the start of one row to the start of the next.
    pub stride: usize,
    /// Blue, green, red (what a desktop gives) instead of red, green, blue.
    pub blue_first: bool,
    pub px: Arc<Vec<u8>>,
}

/// How much each byte of a pixel counts, in 256ths (BT.709, limited range): what a browser takes a video this big for.
struct Weights {
    y: [i32; 3],
    u: [i32; 3],
    v: [i32; 3],
}

impl Weights {
    fn of(blue_first: bool) -> Self {
        let turn = |[r, g, b]: [i32; 3]| if blue_first { [b, g, r] } else { [r, g, b] };
        Self {
            y: turn([47, 157, 16]),
            u: turn([-26, -86, 112]),
            v: turn([112, -102, -10]),
        }
    }
}

fn weigh(px: [i32; 3], by: &[i32; 3], zero: i32) -> u8 {
    (((px[0] * by[0] + px[1] * by[1] + px[2] * by[2] + 128) >> 8) + zero) as u8
}

fn wide(p: &[u8]) -> [i32; 3] {
    [i32::from(p[0]), i32::from(p[1]), i32::from(p[2])]
}

/// Which pixels of a row (or rows of a picture) `from` long make each one of a shorter `to`, and how much of each, in
/// 256ths: by how much of it they cover, so thin lines keep their weight wherever they fall.
struct Mix {
    /// Where the pixels of each start, and where their weights do.
    at: Vec<(usize, usize)>,
    by: Vec<i32>,
}

impl Mix {
    fn new(from: usize, to: usize) -> Self {
        let (mut at, mut by) = (Vec::with_capacity(to), Vec::new());
        for i in 0..to {
            let first = i * from / to;
            at.push((first, by.len()));
            // up to where of this one the pixels before reach, so that the rounded weights always add up to 256
            let mut before = 0;
            for k in first..((i + 1) * from).div_ceil(to) {
                let reach = ((k + 1) * to).min((i + 1) * from) - i * from;
                let reach = (reach * 256 + from / 2) / from;
                by.push((reach - before) as i32);
                before = reach;
            }
        }
        Self { at, by }
    }

    /// The first pixel of the `i`th, and the weights from it on.
    fn of(&self, i: usize) -> (usize, &[i32]) {
        let (first, from) = self.at[i];
        let to = self.at.get(i + 1).map_or(self.by.len(), |n| n.1);
        (first, &self.by[from..to])
    }
}

/// How a picture is brought to its size.
enum Fit {
    Same,
    Half,
    Mixed(Mix, Mix),
}

impl Fit {
    fn new((sw, sh): (usize, usize), (dw, dh): (usize, usize)) -> Self {
        if (dw, dh) == (sw, sh) {
            Self::Same
        } else if (dw * 2, dh * 2) == (sw, sh) {
            Self::Half
        } else {
            Self::Mixed(Mix::new(sw, dw), Mix::new(sh, dh))
        }
    }

    /// The pixels of row `dy` of the picture made from `src`, into `line`; `sum` is room for a row of `src`.
    fn row(&self, src: &Raster, dy: usize, line: &mut [[i32; 3]], sum: &mut Vec<[i32; 4]>) {
        let row = |y: usize| {
            src.px[y * src.stride..][..src.w as usize * 4]
                .as_chunks::<4>()
                .0
        };
        match self {
            Self::Same => {
                for (l, p) in line.iter_mut().zip(row(dy)) {
                    *l = wide(p);
                }
            }
            Self::Half => {
                let (a, b) = (row(dy * 2), row(dy * 2 + 1));
                let pairs = a.as_chunks::<2>().0.iter().zip(b.as_chunks::<2>().0);
                for (l, ([a, b], [c, d])) in line.iter_mut().zip(pairs) {
                    let of = |n: usize| {
                        (i32::from(a[n]) + i32::from(b[n]) + i32::from(c[n]) + i32::from(d[n]) + 2)
                            >> 2
                    };
                    *l = [of(0), of(1), of(2)];
                }
            }
            Self::Mixed(across, down) => {
                sum.clear();
                sum.resize(src.w as usize, [0; 4]);
                let (first, by) = down.of(dy);
                for (y, by) in (first..).zip(by) {
                    for (s, p) in sum.iter_mut().zip(row(y)) {
                        for (s, p) in s.iter_mut().zip(p) {
                            *s += i32::from(*p) * by;
                        }
                    }
                }
                for (dx, l) in line.iter_mut().enumerate() {
                    let (first, by) = across.of(dx);
                    let mut all = [1 << 15; 3];
                    for (s, by) in sum[first..].iter().zip(by) {
                        all = [all[0] + s[0] * by, all[1] + s[1] * by, all[2] + s[2] * by];
                    }
                    *l = all.map(|v| v >> 16);
                }
            }
        }
    }
}

/// The rows of a picture from `top` on (an even number of them), and their chroma.
struct Band<'a> {
    top: usize,
    y: &'a mut [u8],
    u: &'a mut [u8],
    v: &'a mut [u8],
}

fn fill_band(src: &Raster, fit: &Fit, dw: usize, band: Band<'_>) {
    let by = Weights::of(src.blue_first);
    let mut sum = Vec::new();
    let mut line = vec![[0i32; 3]; dw];
    let mut four = vec![[0i32; 3]; dw / 2];
    let Band { top, y, u, v } = band;
    let chroma = u.chunks_mut(dw / 2).zip(v.chunks_mut(dw / 2));
    for (pair, (rows, (us, vs))) in y.chunks_mut(dw * 2).zip(chroma).enumerate() {
        four.fill([0; 3]);
        for (r, out) in rows.chunks_mut(dw).enumerate() {
            fit.row(src, top + pair * 2 + r, &mut line, &mut sum);
            for (o, px) in out.iter_mut().zip(&line) {
                *o = weigh(*px, &by.y, 16);
            }
            for (f, [a, b]) in four.iter_mut().zip(line.as_chunks::<2>().0) {
                *f = [f[0] + a[0] + b[0], f[1] + a[1] + b[1], f[2] + a[2] + b[2]];
            }
        }
        for ((u, v), f) in us.iter_mut().zip(vs).zip(&four) {
            let px = [(f[0] + 2) >> 2, (f[1] + 2) >> 2, (f[2] + 2) >> 2];
            *u = weigh(px, &by.u, 128);
            *v = weigh(px, &by.v, 128);
        }
    }
}

/// Fill `dst` with `src` shrunk to `dst`'s size, on `threads` threads. A `src` with fewer bytes than its size says
/// changes nothing.
pub fn convert(src: &Raster, dst: &mut I420, threads: usize) {
    let (w, h) = (src.w as usize, src.h as usize);
    let size = (dst.w, dst.h);
    if w == 0 || h == 0 || src.stride < w * 4 || src.px.len() < src.stride * (h - 1) + w * 4 {
        return;
    }
    let rows = size.1.div_ceil(threads.max(1) * 2) * 2;
    let bands = dst.y.chunks_mut(size.0 * rows);
    let chroma = size.0 / 2 * (rows / 2);
    let bands = bands.zip(dst.u.chunks_mut(chroma).zip(dst.v.chunks_mut(chroma)));
    let fit = &Fit::new((w, h), size);
    std::thread::scope(|s| {
        for (i, (y, (u, v))) in bands.enumerate() {
            let top = i * rows;
            s.spawn(move || fill_band(src, fit, size.0, Band { top, y, u, v }));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn raster(
        (w, h): (u32, u32),
        pad: usize,
        blue_first: bool,
        px: impl Fn(usize) -> [u8; 3],
    ) -> Raster {
        let stride = w as usize * 4 + pad;
        let mut out = vec![0; stride * h as usize];
        for (y, row) in out.chunks_mut(stride).enumerate() {
            for (x, p) in row[..w as usize * 4]
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .enumerate()
            {
                let [r, g, b] = px(y * w as usize + x);
                *p = if blue_first {
                    [b, g, r, 0]
                } else {
                    [r, g, b, 255]
                };
            }
        }
        Raster {
            w,
            h,
            stride,
            blue_first,
            px: Arc::new(out),
        }
    }

    #[test]
    fn a_wide_screen_is_fitted_to_an_even_smaller_size() {
        assert_eq!(fit(3840, 2160, 1600), (1600, 900));
        assert_eq!(fit(800, 601, 1600), (800, 600));
        assert_eq!(fit(1, 1, 1600), (2, 2));
    }

    #[test]
    fn colours_come_out_as_the_bt709_limited_range_values() {
        let mut out = I420::new(4, 4);
        for (rgb, yuv) in [
            ([255, 255, 255], [235, 128, 128]),
            ([0, 0, 0], [16, 128, 128]),
            ([255, 0, 0], [63, 102, 240]),
            ([0, 0, 255], [32, 240, 118]),
        ] {
            for blue_first in [true, false] {
                convert(&raster((4, 4), 0, blue_first, |_| rgb), &mut out, 1);
                let got = [out.y[5], out.u[1], out.v[1]];
                let near = got.iter().zip(yuv).all(|(a, b)| a.abs_diff(b) <= 1);
                assert!(near, "{rgb:?} came out as {got:?}, not {yuv:?}");
            }
        }
    }

    // the common way (a doubled screen): it must give what averaging each four pixels gives
    #[test]
    fn half_the_size_is_the_average_of_each_four_pixels() {
        let grey = |i: usize| [[0u8, 100, 200, 40, 60, 80, 20, 220][i % 8]; 3];
        let src = raster((4, 4), 8, true, grey);
        let mut got = I420::new(2, 2);
        convert(&src, &mut got, 1);
        let at = |x: usize, y: usize| u32::from(grey(y * 4 + x)[0]);
        let mean = |x: usize, y: usize| {
            let sum = at(x, y) + at(x + 1, y) + at(x, y + 1) + at(x + 1, y + 1);
            [u8::try_from((sum + 2) / 4).unwrap(); 3]
        };
        let small = raster((2, 2), 0, true, |i| mean(i % 2 * 2, i / 2 * 2));
        let mut want = I420::new(2, 2);
        convert(&small, &mut want, 1);
        assert_eq!(got, want);
    }

    #[test]
    fn shrinking_averages_the_block_it_covers() {
        // left half black, right half white, shrunk 4x2 -> 2x2: one black, one white column
        let src = raster(
            (4, 2),
            0,
            true,
            |i| if i % 4 >= 2 { [255; 3] } else { [0; 3] },
        );
        let mut out = I420::new(2, 2);
        convert(&src, &mut out, 1);
        assert_eq!(out.y, [16, 235, 16, 235]);
        // three for every four: an edge between two of them stays sharp
        let mut out = I420::new(6, 2);
        let src = raster(
            (8, 2),
            0,
            true,
            |i| if i % 8 >= 4 { [255; 3] } else { [0; 3] },
        );
        convert(&src, &mut out, 1);
        assert_eq!(out.y[..6], [16, 16, 16, 235, 235, 235]);
        let src = raster(
            (8, 2),
            0,
            true,
            |i| if i % 8 == 1 { [255; 3] } else { [0; 3] },
        );
        convert(&src, &mut out, 1);
        // a line one pixel wide: a quarter falls on the first, half on the second
        assert_eq!(out.y[..6], [71, 126, 16, 16, 16, 16]);
        // a short buffer changes nothing
        let before = out.clone();
        let short = Raster {
            px: Arc::new(src.px[..8].to_vec()),
            ..src
        };
        convert(&short, &mut out, 1);
        assert_eq!(out, before);
    }

    proptest! {
        #[test]
        fn every_size_order_padding_and_number_of_threads_gives_the_same_true_picture(
            (w, h) in (2u32..70, 2u32..50), max in 2usize..70, pad in 0usize..9, seed in any::<u8>(), threads in 2usize..6,
        ) {
            let px = |i: usize| { let v = (i as u8).wrapping_mul(31).wrapping_add(seed); [v, v ^ 0x55, !v] };
            let (dw, dh) = fit(w as usize, h as usize, max);
            let mut one = I420::new(dw, dh);
            convert(&raster((w, h), 0, false, px), &mut one, 1);
            let mut many = I420::new(dw, dh);
            convert(&raster((w, h), pad, true, px), &mut many, threads);
            prop_assert_eq!(&one, &many);
            // a screen of one colour stays that colour, whatever it is shrunk to
            convert(&raster((w, h), pad, true, |_| px(0)), &mut many, threads);
            prop_assert!(many.y.iter().all(|y| *y == many.y[0]) && many.u.iter().all(|u| *u == many.u[0]));
        }
    }
}
