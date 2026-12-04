//! RGBA pixels to the I420 planes an H.264 encoder takes, shrinking a big screen by averaging
//! (not by picking the nearest pixel, which makes text jagged).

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

/// Add up the pixels of `rgba` (`sw` wide) in columns `x0..x1` of row `y`.
fn row_sum(rgba: &[u8], sw: usize, y: usize, (x0, x1): (usize, usize)) -> [u32; 3] {
    let mut sum = [0u32; 3];
    let from = (y * sw + x0) * 4;
    for px in rgba[from..from + (x1 - x0) * 4].as_chunks::<4>().0 {
        sum[0] += u32::from(px[0]);
        sum[1] += u32::from(px[1]);
        sum[2] += u32::from(px[2]);
    }
    sum
}

fn luma([r, g, b]: [i32; 3]) -> u8 {
    (((66 * r + 129 * g + 25 * b + 128) >> 8) + 16).clamp(0, 255) as u8
}

fn chroma([r, g, b]: [i32; 3]) -> (u8, u8) {
    let u = ((-38 * r - 74 * g + 112 * b + 128) >> 8) + 128;
    let v = ((112 * r - 94 * g - 18 * b + 128) >> 8) + 128;
    (u.clamp(0, 255) as u8, v.clamp(0, 255) as u8)
}

/// Fill `dst` with `rgba`, a `sw`×`sh` picture of four bytes a pixel (red, green, blue, alpha),
/// shrunk to `dst`'s size.
pub fn from_rgba(rgba: &[u8], (sw, sh): (usize, usize), dst: &mut I420) {
    if sw == 0 || sh == 0 || rgba.len() < sw * sh * 4 {
        return;
    }
    let (dw, dh) = (dst.w, dst.h);
    // the averaged colour of every pixel of the row above, for the chroma of a pair of rows
    let mut above: Vec<[i32; 3]> = vec![[0; 3]; dw];
    for dy in 0..dh {
        let (y0, y1) = (dy * sh / dh, ((dy + 1) * sh / dh).max(dy * sh / dh + 1));
        let mut row: Vec<[i32; 3]> = Vec::with_capacity(dw);
        for dx in 0..dw {
            let (x0, x1) = (dx * sw / dw, ((dx + 1) * sw / dw).max(dx * sw / dw + 1));
            let mut sum = [0u32; 3];
            for y in y0..y1.min(sh) {
                let s = row_sum(rgba, sw, y, (x0, x1.min(sw)));
                for (a, b) in sum.iter_mut().zip(s) {
                    *a += b;
                }
            }
            let n = ((y1.min(sh) - y0) * (x1.min(sw) - x0)).max(1) as u32;
            row.push(sum.map(|s| ((s + n / 2) / n) as i32));
        }
        for (dx, px) in row.iter().enumerate() {
            dst.y[dy * dw + dx] = luma(*px);
        }
        if dy % 2 == 1 {
            for dx in (0..dw).step_by(2) {
                let mut avg = [0i32; 3];
                for p in [above[dx], above[dx + 1], row[dx], row[dx + 1]] {
                    for (a, c) in avg.iter_mut().zip(p) {
                        *a += c;
                    }
                }
                let (u, v) = chroma(avg.map(|s| (s + 2) / 4));
                let i = (dy / 2) * (dw / 2) + dx / 2;
                dst.u[i] = u;
                dst.v[i] = v;
            }
        }
        above = row;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wide_screen_is_fitted_to_an_even_smaller_size() {
        assert_eq!(fit(3840, 2160, 1600), (1600, 900));
        assert_eq!(fit(800, 601, 1600), (800, 600));
        assert_eq!(fit(1, 1, 1600), (2, 2));
    }

    #[test]
    fn colours_come_out_as_the_standard_limited_range_values() {
        let mut out = I420::new(4, 4);
        let white = vec![255u8; 4 * 4 * 4];
        from_rgba(&white, (4, 4), &mut out);
        assert!(out.y.iter().all(|y| (234..=236).contains(y)));
        assert!(out.u.iter().all(|u| (127..=129).contains(u)));
        let mut red = vec![0u8; 4 * 4 * 4];
        for px in red.as_chunks_mut::<4>().0 {
            px.copy_from_slice(&[255, 0, 0, 255]);
        }
        from_rgba(&red, (4, 4), &mut out);
        assert!(out.v.iter().all(|v| *v > 200) && out.u.iter().all(|u| *u < 100));
    }

    #[test]
    fn shrinking_averages_the_block_it_covers() {
        // left half black, right half white, shrunk 4x2 -> 2x2: one black, one white column
        let mut src = vec![0u8; 4 * 2 * 4];
        for (i, px) in src.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let v = if i % 4 >= 2 { 255 } else { 0 };
            px.copy_from_slice(&[v, v, v, 255]);
        }
        let mut out = I420::new(2, 2);
        from_rgba(&src, (4, 2), &mut out);
        assert_eq!(out.y[0], 16);
        assert!(out.y[1] > 230);
        // a short buffer changes nothing
        let before = out.clone();
        from_rgba(&src[..8], (4, 2), &mut out);
        assert_eq!(out, before);
    }
}
