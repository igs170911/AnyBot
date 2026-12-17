//! Tests of the check of a bare point against the picture it was chosen from.

use super::*;
use proptest::prelude::*;

const W: u32 = 600;
const H: u32 = 400;

fn rect(x: i32, y: i32, w: i32, h: i32) -> Rect {
    Rect { x, y, w, h }
}

fn at() -> impl Strategy<Value = (i32, i32)> {
    (0..W as i32, 0..H as i32)
}

#[test]
fn the_block_is_240_by_108_and_held_inside_the_picture() {
    assert_eq!(block(W, H, (300, 200)), Some(rect(180, 146, 240, 108)));
    assert_eq!(block(W, H, (0, 0)), Some(rect(0, 0, 120, 54)));
    assert_eq!(block(W, H, (599, 399)), Some(rect(479, 345, 121, 55)));
    assert_eq!(block(W, H, (900, 10)), None);
}

#[test]
fn a_few_stray_pixels_are_noise_and_a_wide_change_is_not() {
    let given = Frame::new(W, H, [255; 4]);
    let mut now = given.clone();
    // a blinking cursor: 2 x 14 pixels, far below the share of the block
    now.fill(rect(300, 200, 2, 14), [0, 0, 0, 255]);
    assert!(!changed(&given, &now, (300, 200)));
    // a slight shade on the whole block: each pixel moves by 60 in all three, over 84 together
    let mut shaded = given.clone();
    shaded.fill(rect(180, 146, 240, 108), [195, 195, 195, 255]);
    assert!(changed(&given, &shaded, (300, 200)));
    // a slight shade of 20 in all three: under the per-pixel limit
    let mut faint = given.clone();
    faint.fill(rect(180, 146, 240, 108), [235, 235, 235, 255]);
    assert!(!changed(&given, &faint, (300, 200)));
    // another size is another screen
    assert!(changed(&given, &Frame::new(W + 1, H, [255; 4]), (300, 200)));
}

#[test]
fn only_a_bare_point_of_a_click_or_a_drag_is_checked() {
    use serde_json::json;
    assert!(names_a_point(&json!({"action": "click", "x": 1, "y": 2})));
    assert!(names_a_point(
        &json!({"action": "drag", "x": 1, "y": 2, "to_id": 3})
    ));
    assert!(!names_a_point(
        &json!({"action": "click", "id": 1, "x": 1, "y": 2})
    ));
    assert!(!names_a_point(
        &json!({"action": "click", "name": "OK", "x": 1, "y": 2})
    ));
    assert!(!names_a_point(&json!({"action": "type", "x": 1, "y": 2})));
    assert!(!names_a_point(&json!({"action": "click", "id": 3})));
}

proptest! {
    // INV-screen-4
    #[test]
    fn a_block_that_is_the_same_lets_the_click_through_whatever_is_outside_it(
        (x, y) in at(),
        paint in proptest::collection::vec((0..W as i32, 0..H as i32, 1..60i32, 1..60i32, any::<[u8; 3]>()), 0..8),
    ) {
        let given = Frame::new(W, H, [255; 4]);
        let mut now = given.clone();
        let Some(b) = block(W, H, (x, y)) else { return Ok(()) };
        for (px, py, pw, ph, c) in paint {
            // painted pieces are cut to the parts outside the block: the four strips around it
            for strip in [
                rect(0, 0, W as i32, b.y),
                rect(0, b.y + b.h, W as i32, H as i32 - b.y - b.h),
                rect(0, b.y, b.x, b.h),
                rect(b.x + b.w, b.y, W as i32 - b.x - b.w, b.h),
            ] {
                let (x0, y0) = (px.max(strip.x), py.max(strip.y));
                let (x1, y1) = ((px + pw).min(strip.x + strip.w), (py + ph).min(strip.y + strip.h));
                if x1 > x0 && y1 > y0 {
                    now.fill(rect(x0, y0, x1 - x0, y1 - y0), [c[0], c[1], c[2], 255]);
                }
            }
        }
        prop_assert!(!changed(&given, &now, (x, y)));
        prop_assert!(!changed(&given, &given, (x, y)));
    }

    // INV-screen-4
    #[test]
    fn more_pixels_changed_than_the_limit_in_the_block_always_stops_the_click(
        (x, y) in at(),
        extra in 1usize..200,
        from in any::<[u8; 3]>(),
    ) {
        let Some(b) = block(W, H, (x, y)) else { return Ok(()) };
        let given = Frame::new(W, H, [from[0], from[1], from[2], 255]);
        let mut now = given.clone();
        let n = (b.w * b.h) as usize;
        let limit = (n as f64 * SHARE).min(MOST);
        // the first `limit + extra` pixels of the block (in rows) turn to the opposite colour: a difference of 255 or more
        let count = (limit as usize + extra).min(n);
        for i in 0..count {
            let (px, py) = (b.x as usize + i % b.w as usize, b.y as usize + i / b.w as usize);
            let o = (py * W as usize + px) * 4;
            for (k, c) in from.iter().enumerate() {
                now.rgba[o + k] = if *c < 128 { 255 } else { 0 };
            }
        }
        // the three channels together differ by at least 3 * 128 > 84 on every changed pixel, and `count` is over the limit
        prop_assert!(count as f64 > limit);
        prop_assert!(changed(&given, &now, (x, y)));
    }
}
