//! What of a window the window in front leaves showing: only there can a change of pixels say the window changed (M6-polish.2).

use crate::backend::Rect;

/// Whether `inner` lies wholly inside `outer`.
pub(crate) fn inside(inner: Rect, outer: Rect) -> bool {
    inner.x >= outer.x
        && inner.y >= outer.y
        && inner.x + inner.w <= outer.x + outer.w
        && inner.y + inner.h <= outer.y + outer.h
}

/// The parts of `window` that `cover` does not hide: at most four rectangles that do not overlap, with nothing of
/// `cover` in them, and between them every pixel of `window` outside `cover`.
pub(crate) fn parts(window: Rect, cover: Rect) -> Vec<Rect> {
    let (left, top) = (window.x.max(cover.x), window.y.max(cover.y));
    let right = (window.x + window.w).min(cover.x + cover.w);
    let bottom = (window.y + window.h).min(cover.y + cover.h);
    if right <= left || bottom <= top {
        return vec![window];
    }
    let (wr, wb) = (window.x + window.w, window.y + window.h);
    [
        (window.x, window.y, window.w, top - window.y),
        (window.x, bottom, window.w, wb - bottom),
        (window.x, top, left - window.x, bottom - top),
        (right, top, wr - right, bottom - top),
    ]
    .into_iter()
    .filter(|&(_, _, w, h)| w > 0 && h > 0)
    .map(|(x, y, w, h)| Rect { x, y, w, h })
    .collect()
}

#[cfg(test)]
mod tests;
