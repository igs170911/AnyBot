//! Tests of the numbers of pictures nothing can be read of, and of what is told once.

use proptest::prelude::*;

use super::*;
use crate::backend::{App, Element, Rect};

fn page(color: u8) -> Frame {
    Frame::new(1280, 720, [color, color, color, 255])
}

fn with(mut f: Frame, r: (i32, i32, i32, i32)) -> Frame {
    let (x, y, w, h) = r;
    f.fill(Rect { x, y, w, h }, [0, 0, 0, 255]);
    f
}

// INV-screen-16
#[test]
fn a_blinking_cursor_or_the_next_minute_is_the_same_picture_and_another_post_is_not() {
    let mut p = Pictures::default();
    let n = p.number(&page(200));
    assert_eq!(p.number(&with(page(200), (300, 200, 2, 36))), n, "a cursor");
    assert_eq!(p.number(&with(page(200), (650, 8, 20, 16))), n, "a clock");
    let post = with(page(200), (300, 300, 400, 120));
    assert_eq!(p.number(&post), n + 1);
    assert_eq!(p.number(&page(200)), n, "back again");
    // a number is never given to another picture, also after the window could be read in between
    p.forget();
    assert_eq!(p.number(&post), n + 2);
}

proptest! {
    // INV-screen-16
    #[test]
    fn pictures_have_one_number_exactly_when_they_are_the_same(
        seen in proptest::collection::vec(0u8..4, 1..20),
    ) {
        let mut p = Pictures::default();
        let given: Vec<u32> = seen.iter().map(|c| p.number(&page(c * 60))).collect();
        for (i, a) in seen.iter().enumerate() {
            for (j, b) in seen.iter().enumerate() {
                prop_assert_eq!(a == b, given[i] == given[j]);
            }
        }
    }
}

#[test]
fn a_window_is_unread_when_only_other_windows_tell_their_elements() {
    let mut shot = Shot {
        frame: page(1),
        elements: Vec::new(),
        front: App {
            program: "Google-chrome".into(),
            title: String::new(),
        },
    };
    assert!(unread(&shot));
    let of = |app: &str| Element {
        app: app.into(),
        ..Element::default()
    };
    shot.elements.push(of("files"));
    assert!(unread(&shot));
    shot.elements.push(of("Google-chrome"));
    assert!(!unread(&shot));
}
