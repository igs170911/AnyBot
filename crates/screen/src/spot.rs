//! Before a click or a drag at bare coordinates (M6-polish.3a): the place aimed at must still look the way it did in the
//! picture the Bot chose it from. Nothing numbered stands behind a bare point, so the pixels around it are all there is
//! to tell that a popup, a page load or a moved window took its place since.

use serde_json::Value;

use crate::act::{int, text};
use crate::backend::Rect;
use crate::frame::Frame;

/// The size of the block around the point that is compared, in screen pixels.
const WIDE: i32 = 240;
const HIGH: i32 = 108;
/// A pixel counts as different when its three channels differ by more than this together (a blinking cursor and JPEG
/// noise stay below it).
const PER_PIXEL: u32 = 84;
/// The block changed when more pixels than this many differ: the smaller of this and `SHARE` of the block.
const MOST: f64 = 320.0;
const SHARE: f64 = 0.003;

/// Whether the arguments aim at a point alone: a click or a drag with `x` and `y` and no element number or name (those
/// are judged by `stale`).
pub(crate) fn names_a_point(args: &Value) -> bool {
    matches!(text(args, "action"), Some("click" | "drag"))
        && args.get("id").is_none()
        && text(args, "name").is_none()
        && int(args, "x").is_some()
        && int(args, "y").is_some()
}

/// The block around `at`, held inside a picture of `w` by `h`; `None` when `at` is not in it.
pub(crate) fn block(w: u32, h: u32, at: (i32, i32)) -> Option<Rect> {
    let (w, h) = (i32::try_from(w).ok()?, i32::try_from(h).ok()?);
    let (x0, y0) = ((at.0 - WIDE / 2).max(0), (at.1 - HIGH / 2).max(0));
    let (x1, y1) = ((at.0 + WIDE / 2).min(w), (at.1 + HIGH / 2).min(h));
    (x1 > x0 && y1 > y0).then_some(Rect {
        x: x0,
        y: y0,
        w: x1 - x0,
        h: y1 - y0,
    })
}

/// Whether the block around `at` is no longer what `given` showed there. A picture of another size is another screen.
pub(crate) fn changed(given: &Frame, now: &Frame, at: (i32, i32)) -> bool {
    if (given.w, given.h) != (now.w, now.h) || given.rgba.len() != now.rgba.len() {
        return true;
    }
    let Some(r) = block(now.w, now.h, at) else {
        return false;
    };
    let (x0, y0) = (r.x as usize, r.y as usize);
    let (w, h) = (r.w as usize, r.h as usize);
    let row = now.w as usize * 4;
    let mut differing = 0usize;
    for y in y0..y0 + h {
        let a = &given.rgba[y * row + x0 * 4..y * row + (x0 + w) * 4];
        let b = &now.rgba[y * row + x0 * 4..y * row + (x0 + w) * 4];
        if a == b {
            continue;
        }
        let (a, b) = (a.as_chunks::<4>().0, b.as_chunks::<4>().0);
        differing += a
            .iter()
            .zip(b)
            .filter(|(p, q)| {
                let d: u32 = (0..3).map(|i| u32::from(p[i].abs_diff(q[i]))).sum();
                d > PER_PIXEL
            })
            .count();
    }
    differing as f64 > MOST.min((w * h) as f64 * SHARE)
}

#[cfg(test)]
mod tests;
