//! The numbers on the picture the model gets (#555, after the old AnyBot's `marks::draw`): every
//! numbered element has a coloured frame and its number in a small label at its top-left corner,
//! the same number as in the list, so the model matches what it sees with what it can press.

use crate::backend::Rect;
use crate::frame::{Frame, fit};
use crate::table::{MAX_ELEMENTS, Numbered, shown_rect};

/// The frame colours, taken in turn so neighbours differ.
const COLOURS: [[u8; 4]; 6] = [
    [230, 57, 70, 255],
    [29, 120, 230, 255],
    [40, 160, 70, 255],
    [220, 120, 0, 255],
    [150, 60, 200, 255],
    [0, 150, 160, 255],
];
const WHITE: [u8; 4] = [255, 255, 255, 255];

/// Digits 0–9, 3 pixels wide and 5 high, a row per number (bit 2 is the left pixel).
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
/// How many picture pixels one pixel of a digit is.
const DOT: i32 = 2;
const PAD: i32 = 1;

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

/// `n` in white on `bg`, with its top-left corner at (`x`, `y`).
fn label(f: &mut Frame, n: u32, x: i32, y: i32, bg: [u8; 4]) {
    let text = n.to_string();
    let len = i32::try_from(text.len()).unwrap_or(1);
    let w = len * 4 * DOT - DOT + 2 * PAD;
    let h = 5 * DOT + 2 * PAD;
    f.fill(Rect { x, y, w, h }, bg);
    for (i, ch) in text.bytes().enumerate() {
        let d = usize::from(ch - b'0');
        let left = x + PAD + i32::try_from(i).unwrap_or(0) * 4 * DOT;
        for (row, bits) in DIGITS[d].iter().enumerate() {
            for col in 0..3 {
                if bits & (4 >> col) != 0 {
                    let r = Rect {
                        x: left + col * DOT,
                        y: y + PAD + i32::try_from(row).unwrap_or(0) * DOT,
                        w: DOT,
                        h: DOT,
                    };
                    f.fill(r, WHITE);
                }
            }
        }
    }
}

/// The screen as the model sees it: shrunk to the picture's size, with the elements framed and numbered.
pub(crate) fn marked(frame: &Frame, elements: &[Numbered], scale: f64) -> Frame {
    let (w, h, _) = fit(frame.w, frame.h);
    let mut shot = if (w, h) == (frame.w, frame.h) {
        frame.clone()
    } else {
        frame.resized(w, h)
    };
    for (i, e) in elements.iter().take(MAX_ELEMENTS).enumerate() {
        let c = COLOURS[i % COLOURS.len()];
        let r = shown_rect(e.el.rect, scale);
        outline(&mut shot, r, c);
        label(&mut shot, e.n, r.x, r.y, c);
    }
    shot
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::Element;

    fn el(n: u32, x: i32, y: i32) -> Numbered {
        Numbered {
            n,
            el: Element {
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
    fn each_element_gets_a_frame_and_its_number() {
        let black = [0, 0, 0, 255];
        let screen = Frame::new(200, 100, black);
        let out = marked(&screen, &[el(7, 10, 10), el(12, 100, 50)], 1.0);
        assert_eq!((out.w, out.h), (200, 100));
        // the frame's right edge is in the first colour, the inside stays as it was
        assert_eq!(px(&out, 49, 25), COLOURS[0]);
        assert_eq!(px(&out, 30, 25), black);
        // the label: the background colour and white dots of the "7" (its top row is full)
        assert_eq!(px(&out, 10, 10), COLOURS[0]);
        assert_eq!(px(&out, 11, 11), WHITE);
        // the "1" of 12 is its middle column
        assert_eq!(px(&out, 103, 51), WHITE);
        assert_eq!(px(&out, 100, 50), COLOURS[1]);
    }

    // FR-scr-1
    #[test]
    fn a_big_screen_is_shrunk_and_the_frames_follow() {
        let screen = Frame::new(2048, 1024, [0, 0, 0, 255]);
        let out = marked(&screen, &[el(1, 200, 200)], 2.0);
        assert_eq!((out.w, out.h), (1024, 512));
        assert_eq!(px(&out, 100, 100), COLOURS[0]);
        // an element off the picture is clamped away, nothing breaks
        let off = marked(&screen, &[el(3, 5000, 5000)], 2.0);
        assert_eq!((off.w, off.h), (1024, 512));
    }
}
