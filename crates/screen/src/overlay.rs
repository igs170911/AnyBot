//! Visual feedback overlays drawn on screenshots sent to vision models:
//! last click crosshair, pointer marker, coordinate grid when accessibility
//! elements are sparse, and original-coordinate rulers on zoomed crops.

use crate::backend::Rect;
use crate::frame::Frame;

const RED: [u8; 4] = [235, 45, 45, 255];
const CYAN: [u8; 4] = [0, 180, 210, 255];
const WHITE: [u8; 4] = [255, 255, 255, 255];
const DARK_BG: [u8; 4] = [24, 24, 28, 255];
const GRID_ALPHA: u32 = 85;
const GRID_COLOR: [u8; 3] = [80, 140, 220];

/// 3x5 bitmap digits 0-9 (bit 2 is the leftmost pixel).
const DIGITS: [[u8; 5]; 10] = [
    [7, 5, 5, 5, 7],
    [2, 6, 2, 2, 7],
    [7, 1, 7, 4, 7],
    [7, 1, 7, 1, 7],
    [5, 5, 7, 1, 1],
    [7, 4, 7, 1, 7],
    [7, 4, 7, 5, 7],
    [7, 1, 1, 1, 1],
    [7, 5, 7, 5, 7],
    [7, 5, 7, 1, 7],
];

/// Blend `color` with alpha `a` (0..=255) onto one pixel at `(x, y)`.
fn blend_px(f: &mut Frame, x: i32, y: i32, color: [u8; 3], a: u32) {
    if x < 0 || y < 0 {
        return;
    }
    let (ux, uy) = (x as u32, y as u32);
    if ux >= f.w || uy >= f.h {
        return;
    }
    let i = ((uy * f.w + ux) * 4) as usize;
    let inv = 255 - a;
    for (c, &fg) in color.iter().enumerate() {
        let bg = u32::from(f.rgba[i + c]);
        f.rgba[i + c] = ((u32::from(fg) * a + bg * inv) / 255) as u8;
    }
}

/// Draw small white digits on a dark pill at `(x, y)`.
pub(crate) fn draw_number(f: &mut Frame, n: i64, x: i32, y: i32, bg: [u8; 4], dot: i32) {
    let text = n.max(0).to_string();
    let len = i32::try_from(text.len()).unwrap_or(1);
    let pad = 1;
    let w = len * 4 * dot - dot + 2 * pad;
    let h = 5 * dot + 2 * pad;
    f.fill(Rect { x, y, w, h }, bg);
    for (i, ch) in text.bytes().enumerate() {
        let d = usize::from(ch.saturating_sub(b'0')).min(9);
        let left = x + pad + i32::try_from(i).unwrap_or(0) * 4 * dot;
        for (row, bits) in DIGITS[d].iter().enumerate() {
            for col in 0..3 {
                if bits & (4 >> col) != 0 {
                    f.fill(
                        Rect {
                            x: left + col * dot,
                            y: y + pad + i32::try_from(row).unwrap_or(0) * dot,
                            w: dot,
                            h: dot,
                        },
                        WHITE,
                    );
                }
            }
        }
    }
}

/// High-contrast red-and-white crosshair showing where the last click/drag landed.
pub(crate) fn draw_crosshair(f: &mut Frame, cx: i32, cy: i32) {
    const ARM: i32 = 12;
    const BOX: i32 = 6;
    // white halo behind arms and box so it stands out on both light and dark UIs
    f.fill(
        Rect {
            x: cx - ARM - 1,
            y: cy - 2,
            w: (ARM + 1) * 2 + 1,
            h: 5,
        },
        WHITE,
    );
    f.fill(
        Rect {
            x: cx - 2,
            y: cy - ARM - 1,
            w: 5,
            h: (ARM + 1) * 2 + 1,
        },
        WHITE,
    );
    f.fill(
        Rect {
            x: cx - ARM,
            y: cy - 1,
            w: ARM * 2 + 1,
            h: 3,
        },
        RED,
    );
    f.fill(
        Rect {
            x: cx - 1,
            y: cy - ARM,
            w: 3,
            h: ARM * 2 + 1,
        },
        RED,
    );
    // hollow box around center so the clicked pixel stays visible
    for side in [
        Rect {
            x: cx - BOX,
            y: cy - BOX,
            w: BOX * 2 + 1,
            h: 2,
        },
        Rect {
            x: cx - BOX,
            y: cy + BOX - 1,
            w: BOX * 2 + 1,
            h: 2,
        },
        Rect {
            x: cx - BOX,
            y: cy - BOX,
            w: 2,
            h: BOX * 2 + 1,
        },
        Rect {
            x: cx + BOX - 1,
            y: cy - BOX,
            w: 2,
            h: BOX * 2 + 1,
        },
    ] {
        f.fill(side, RED);
    }
}

/// Small cyan cross marking the current pointer location when distinct from the last click.
pub(crate) fn draw_cursor(f: &mut Frame, cx: i32, cy: i32) {
    const ARM: i32 = 7;
    f.fill(
        Rect {
            x: cx - ARM,
            y: cy - 1,
            w: ARM * 2 + 1,
            h: 3,
        },
        WHITE,
    );
    f.fill(
        Rect {
            x: cx - 1,
            y: cy - ARM,
            w: 3,
            h: ARM * 2 + 1,
        },
        WHITE,
    );
    f.fill(
        Rect {
            x: cx - ARM + 1,
            y: cy,
            w: (ARM - 1) * 2 + 1,
            h: 1,
        },
        CYAN,
    );
    f.fill(
        Rect {
            x: cx,
            y: cy - ARM + 1,
            w: 1,
            h: (ARM - 1) * 2 + 1,
        },
        CYAN,
    );
}

/// Light coordinate grid with edge labels every `step` pixels, used when few accessibility elements are found.
pub(crate) fn draw_grid(f: &mut Frame, step: i32) {
    let step = step.max(20);
    let (w, h) = (
        i32::try_from(f.w).unwrap_or(0),
        i32::try_from(f.h).unwrap_or(0),
    );
    let mut x = step;
    while x < w {
        for y in 0..h {
            blend_px(f, x, y, GRID_COLOR, GRID_ALPHA);
        }
        draw_number(f, i64::from(x), x + 2, 2, DARK_BG, 1);
        x += step;
    }
    let mut y = step;
    while y < h {
        for x in 0..w {
            blend_px(f, x, y, GRID_COLOR, GRID_ALPHA);
        }
        draw_number(f, i64::from(y), 2, y + 2, DARK_BG, 1);
        y += step;
    }
}

/// Draw coordinate grid lines only inside cells marked `true` in a `cols × rows` mask,
/// keeping dense UI regions uncluttered while giving coordinate references on empty work areas
/// (such as a file manager's icon view or a canvas).
pub(crate) fn draw_grid_cells(f: &mut Frame, step: i32, cols: usize, rows: usize, empty: &[bool]) {
    let step = step.max(20);
    let (w, h) = (
        i32::try_from(f.w).unwrap_or(0),
        i32::try_from(f.h).unwrap_or(0),
    );
    if w <= 0 || h <= 0 || cols == 0 || rows == 0 || empty.len() != cols * rows {
        return;
    }
    let is_empty = |x: i32, y: i32| {
        let cx = ((x as usize) * cols / (w as usize)).min(cols - 1);
        let cy = ((y as usize) * rows / (h as usize)).min(rows - 1);
        empty[cy * cols + cx]
    };
    let mut x = step;
    while x < w {
        let mut labeled = false;
        for y in 0..h {
            if is_empty(x, y) {
                blend_px(f, x, y, GRID_COLOR, GRID_ALPHA);
                if !labeled {
                    draw_number(f, i64::from(x), x + 2, y + 2, DARK_BG, 1);
                    labeled = true;
                }
            }
        }
        x += step;
    }
    let mut y = step;
    while y < h {
        let mut labeled = false;
        for x in 0..w {
            if is_empty(x, y) {
                blend_px(f, x, y, GRID_COLOR, GRID_ALPHA);
                if !labeled {
                    draw_number(f, i64::from(y), x + 2, y + 2, DARK_BG, 1);
                    labeled = true;
                }
            }
        }
        y += step;
    }
}

/// Coordinate grid and labels in original screenshot pixels on a zoomed crop starting at `(origin_x, origin_y)`.
pub(crate) fn draw_zoom_ruler(f: &mut Frame, origin_x: i64, origin_y: i64, times: f64) {
    if times <= 0.0 {
        return;
    }
    // pick a clean step in original screenshot pixels so lines stay ~80-120px apart on the enlarged image
    let raw_step = (100.0 / times).round() as i64;
    let step = match raw_step {
        ..=25 => 20,
        26..=60 => 50,
        _ => 100,
    };
    let (w, h) = (
        i32::try_from(f.w).unwrap_or(0),
        i32::try_from(f.h).unwrap_or(0),
    );
    let first_x = ((origin_x / step) + 1) * step;
    let mut ox = first_x;
    loop {
        let px = ((ox - origin_x) as f64 * times).round() as i32;
        if px >= w {
            break;
        }
        if px > 0 {
            for y in 0..h {
                blend_px(f, px, y, GRID_COLOR, GRID_ALPHA);
            }
            draw_number(f, ox, px + 2, 2, DARK_BG, 1);
        }
        ox += step;
    }
    let first_y = ((origin_y / step) + 1) * step;
    let mut oy = first_y;
    loop {
        let py = ((oy - origin_y) as f64 * times).round() as i32;
        if py >= h {
            break;
        }
        if py > 0 {
            for x in 0..w {
                blend_px(f, x, py, GRID_COLOR, GRID_ALPHA);
            }
            draw_number(f, oy, 2, py + 2, DARK_BG, 1);
        }
        oy += step;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn px(f: &Frame, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * f.w + x) * 4) as usize;
        [f.rgba[i], f.rgba[i + 1], f.rgba[i + 2], f.rgba[i + 3]]
    }

    #[test]
    fn crosshair_and_cursor_draw_visible_markers_at_the_target() {
        let mut f = Frame::new(80, 80, [240, 240, 240, 255]);
        draw_crosshair(&mut f, 40, 40);
        assert_eq!(px(&f, 40, 40), RED);
        assert_eq!(px(&f, 40, 40 - 6), RED);
        draw_cursor(&mut f, 20, 20);
        assert_eq!(px(&f, 20, 20), CYAN);
    }

    #[test]
    fn grid_and_zoom_ruler_draw_lines_and_labels_without_panicking() {
        let mut f = Frame::new(260, 260, [255, 255, 255, 255]);
        draw_grid(&mut f, 100);
        // line at x = 100 is blended away from pure white
        assert_ne!(px(&f, 100, 150), [255, 255, 255, 255]);
        // label background near (102, 2)
        assert_eq!(px(&f, 102, 2), DARK_BG);

        let mut z = Frame::new(300, 300, [255, 255, 255, 255]);
        draw_zoom_ruler(&mut z, 110, 210, 2.0);
        // step=50 => first original x is 150 => zoomed px = (150-110)*2 = 80
        assert_ne!(px(&z, 80, 150), [255, 255, 255, 255]);
        assert_eq!(px(&z, 82, 2), DARK_BG);
    }
}
