//! The visible parts of a window cover exactly what the window in front does not.

use super::*;
use proptest::prelude::*;

fn rect() -> impl Strategy<Value = Rect> {
    (-20i32..60, -20i32..60, 1i32..60, 1i32..60).prop_map(|(x, y, w, h)| Rect { x, y, w, h })
}

fn has(r: &Rect, x: i32, y: i32) -> bool {
    r.contains(x, y)
}

proptest! {
    // INV-screen-3
    #[test]
    fn the_parts_are_exactly_the_pixels_of_the_window_outside_the_cover(w in rect(), c in rect()) {
        let got = parts(w, c);
        for y in -25..85 {
            for x in -25..85 {
                let want = has(&w, x, y) && !has(&c, x, y);
                let n = got.iter().filter(|p| has(p, x, y)).count();
                prop_assert_eq!(n, usize::from(want), "({}, {})", x, y);
            }
        }
        prop_assert!(got.len() <= 4);
    }

    #[test]
    fn a_window_inside_the_cover_has_no_part_and_inside_means_inside(w in rect(), c in rect()) {
        prop_assert_eq!(inside(w, c), parts(w, c).is_empty());
    }
}

#[test]
fn a_window_beside_the_cover_is_all_visible() {
    let w = Rect {
        x: 0,
        y: 0,
        w: 10,
        h: 10,
    };
    let c = Rect {
        x: 10,
        y: 0,
        w: 10,
        h: 10,
    };
    assert_eq!(parts(w, c), vec![w]);
}
