//! The numbers on the picture the model gets (#555, after the old AnyBot's `marks::draw`): every
//! listed element has a coloured frame and its number in a small label (nudged aside when
//! neighbours collide), plus optional click/cursor markers and a coordinate grid when elements
//! are sparse.

use crate::backend::Rect;
use crate::frame::{Frame, fit};
use crate::overlay;
use crate::table::{MAX_ELEMENTS, Numbered, listed, shown_rect};

/// The frame colours, taken in turn so neighbours differ.
const COLOURS: [[u8; 4]; 6] = [
    [230, 57, 70, 255],
    [29, 120, 230, 255],
    [40, 160, 70, 255],
    [220, 120, 0, 255],
    [150, 60, 200, 255],
    [0, 150, 160, 255],
];

/// How many picture pixels one pixel of a digit is.
const DOT: i32 = 2;
const PAD: i32 = 1;
/// Fewer than this many listed elements triggers a coordinate grid for visual clicking.
const SPARSE_ELEMENTS: usize = 3;
/// Spacing (in shown pixels) of the coordinate grid on sparse screens.
const GRID_STEP: i32 = 100;

/// Optional visual markers in native screen pixels to draw on top of the screenshot.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Focus {
    /// Where the last click/drag landed (red-and-white crosshair).
    pub clicked: Option<(i32, i32)>,
    /// Current mouse cursor location (cyan cross, skipped if close to `clicked`).
    pub cursor: Option<(i32, i32)>,
}

/// A rectangle's outline, one pixel wide.
fn outline(f: &mut Frame, r: Rect, c: [u8; 4]) {
    let (x, y, w, h) = (r.x, r.y, r.w, r.h);
    for side in [
        Rect { x, y, w, h: 1 },
        Rect {
            x,
            y: y + h - 1,
            w,
            h: 1,
        },
        Rect { x, y, w: 1, h },
        Rect {
            x: x + w - 1,
            y,
            w: 1,
            h,
        },
    ] {
        f.fill(side, c);
    }
}

fn label_size(n: u32) -> (i32, i32) {
    let len = i32::try_from(n.to_string().len()).unwrap_or(1);
    (len * 4 * DOT - DOT + 2 * PAD, 5 * DOT + 2 * PAD)
}

fn overlaps(a: Rect, b: Rect) -> bool {
    a.x < b.x + b.w && a.x + a.w > b.x && a.y < b.y + b.h && a.y + a.h > b.y
}

/// Pick a label position for element `r` that avoids overlapping `placed` when possible.
fn place_label(r: Rect, (lw, lh): (i32, i32), bounds: (i32, i32), placed: &[Rect]) -> Rect {
    let candidates = [
        (r.x, r.y),
        (r.x + r.w - lw, r.y),
        (r.x, r.y - lh),
        (r.x, r.y + r.h - lh),
        (r.x, r.y + r.h),
    ];
    let in_bounds =
        |c: Rect| c.x >= 0 && c.y >= 0 && c.x + c.w <= bounds.0 && c.y + c.h <= bounds.1;
    for (x, y) in candidates {
        let cand = Rect { x, y, w: lw, h: lh };
        if in_bounds(cand) && !placed.iter().any(|p| overlaps(*p, cand)) {
            return cand;
        }
    }
    Rect {
        x: r.x.clamp(0, (bounds.0 - lw).max(0)),
        y: r.y.clamp(0, (bounds.1 - lh).max(0)),
        w: lw,
        h: lh,
    }
}

fn to_shown(pt: (i32, i32), scale: f64) -> (i32, i32) {
    let s = if scale > 0.0 { scale } else { 1.0 };
    (
        (f64::from(pt.0) / s).round() as i32,
        (f64::from(pt.1) / s).round() as i32,
    )
}

/// The screen as the model sees it: shrunk to the picture's size, with only listed elements framed
/// and numbered, optional coordinate grid on sparse screens, and click/cursor feedback markers.
pub(crate) fn marked(frame: &Frame, elements: &[Numbered], scale: f64, focus: Focus) -> Frame {
    let (w, h, _) = fit(frame.w, frame.h);
    let mut shot = if (w, h) == (frame.w, frame.h) {
        frame.clone()
    } else {
        frame.resized(w, h)
    };
    let listed_els: Vec<&Numbered> = elements
        .iter()
        .take(MAX_ELEMENTS)
        .filter(|e| listed(&e.el))
        .collect();
    if listed_els.len() < SPARSE_ELEMENTS && shot.w >= 200 && shot.h >= 200 {
        overlay::draw_grid(&mut shot, GRID_STEP);
    }
    let bounds = (
        i32::try_from(shot.w).unwrap_or(0),
        i32::try_from(shot.h).unwrap_or(0),
    );
    let mut placed: Vec<Rect> = Vec::with_capacity(listed_els.len());
    for (i, e) in listed_els.iter().enumerate() {
        let c = COLOURS[i % COLOURS.len()];
        let r = shown_rect(e.el.rect, scale);
        outline(&mut shot, r, c);
        let box_rect = place_label(r, label_size(e.n), bounds, &placed);
        overlay::draw_number(&mut shot, i64::from(e.n), box_rect.x, box_rect.y, c, DOT);
        placed.push(box_rect);
    }
    let clicked = focus.clicked.map(|p| to_shown(p, scale));
    if let Some((cx, cy)) = clicked {
        overlay::draw_crosshair(&mut shot, cx, cy);
    }
    if let Some((ux, uy)) = focus.cursor.map(|p| to_shown(p, scale)) {
        let close = clicked.is_some_and(|(cx, cy)| (cx - ux).abs() <= 8 && (cy - uy).abs() <= 8);
        if !close {
            overlay::draw_cursor(&mut shot, ux, uy);
        }
    }
    shot
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::Element;

    fn el(n: u32, role: &str, x: i32, y: i32) -> Numbered {
        Numbered {
            n,
            el: Element {
                role: role.to_owned(),
                rect: Rect { x, y, w: 40, h: 20 },
                ..Element::default()
            },
        }
    }

    fn px(f: &Frame, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * f.w + x) * 4) as usize;
        [f.rgba[i], f.rgba[i + 1], f.rgba[i + 2], f.rgba[i + 3]]
    }

    // FR-scr-1
    #[test]
    fn each_listed_element_gets_a_frame_and_containers_are_skipped() {
        let black = [0, 0, 0, 255];
        let screen = Frame::new(200, 100, black);
        let els = [
            el(1, "panel", 5, 5),
            el(7, "button", 10, 10),
            el(12, "button", 100, 50),
            el(15, "button", 150, 50),
        ];
        let out = marked(&screen, &els, 1.0, Focus::default());
        assert_eq!((out.w, out.h), (200, 100));
        // unlisted panel is not drawn
        assert_eq!(px(&out, 5, 5), black);
        // the first listed button gets colour 0
        assert_eq!(px(&out, 49, 25), COLOURS[0]);
        assert_eq!(px(&out, 30, 25), black);
        assert_eq!(px(&out, 10, 10), COLOURS[0]);
        assert_eq!(px(&out, 11, 11), [255, 255, 255, 255]);
        assert_eq!(px(&out, 100, 50), COLOURS[1]);
    }

    // FR-scr-1
    #[test]
    fn a_big_screen_is_shrunk_and_the_frames_follow() {
        let screen = Frame::new(2560, 1440, [0, 0, 0, 255]);
        let els = [
            el(1, "button", 200, 200),
            el(2, "button", 400, 200),
            el(3, "button", 600, 200),
        ];
        let out = marked(&screen, &els, 2.0, Focus::default());
        assert_eq!((out.w, out.h), (1280, 720));
        assert_eq!(px(&out, 100, 100), COLOURS[0]);
        let off = marked(
            &screen,
            &[el(3, "button", 5000, 5000)],
            2.0,
            Focus::default(),
        );
        assert_eq!((off.w, off.h), (1280, 720));
    }

    #[test]
    fn colliding_labels_nudge_to_another_corner_and_sparse_screens_get_a_grid() {
        let screen = Frame::new(240, 240, [255, 255, 255, 255]);
        // two overlapping buttons at the same origin: second label should move off (10, 10)
        let a = el(1, "button", 10, 10);
        let b = el(2, "button", 10, 10);
        let p1 = place_label(a.el.rect, label_size(1), (240, 240), &[]);
        let p2 = place_label(b.el.rect, label_size(2), (240, 240), &[p1]);
        assert!(!overlaps(p1, p2));

        // sparse screen (< 3 listed elements) draws the coordinate grid at x=100
        let sparse = marked(
            &screen,
            &[],
            1.0,
            Focus {
                clicked: Some((50, 50)),
                cursor: None,
            },
        );
        assert_ne!(px(&sparse, 100, 150), [255, 255, 255, 255]);
        // click crosshair at (50, 50)
        assert_eq!(px(&sparse, 50, 50), [235, 45, 45, 255]);
    }
}
