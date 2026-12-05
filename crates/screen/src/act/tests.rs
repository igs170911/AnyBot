//! Tests of where an action points: whether a kept look still holds for it.

use super::*;
use crate::backend::{Element, Rect, Shot};
use crate::frame::Frame;

fn shot() -> Shot {
    Shot {
        frame: Frame::new(200, 100, [255; 4]),
        elements: Vec::new(),
        front: crate::backend::App::default(),
    }
}

fn button() -> Numbered {
    Numbered {
        n: 1,
        el: Element {
            rect: Rect {
                x: 10,
                y: 10,
                w: 40,
                h: 20,
            },
            ..Element::default()
        },
    }
}

// FR-scr-12
#[test]
fn a_kept_look_holds_for_an_element_only_while_its_box_looks_the_same() {
    let kept = shot();
    let hit = Hit {
        el: Some(button()),
        at: (30, 20),
    };
    let mut now = kept.frame.clone();
    // something changed elsewhere on the screen: the button is still the button
    now.fill(
        Rect {
            x: 120,
            y: 10,
            w: 50,
            h: 50,
        },
        [0, 0, 0, 255],
    );
    assert!(unchanged(&kept, &now, &hit));
    // a dialog over the button: the number is read again
    now.fill(
        Rect {
            x: 0,
            y: 0,
            w: 60,
            h: 60,
        },
        [0, 0, 0, 255],
    );
    assert!(!unchanged(&kept, &now, &hit));
    // a bare point: a small square around it counts
    let point = Hit {
        el: None,
        at: (140, 30),
    };
    assert!(!unchanged(&kept, &now, &point));
    assert!(unchanged(&kept, &kept.frame, &point));
}
