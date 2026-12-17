//! Where the window in front is on the screen (native/read/front.rs), over the fake driver's list of windows.

use std::sync::Arc;

use anybot_screen::{App, Backend, Rect};

use crate::native::{FakeInput, dir, native, writer};

fn tell_driver_broken(d: &std::path::Path, tool: &str) {
    assert!(std::fs::write(d.join("tools-broken"), tool).is_ok());
}

#[tokio::test]
async fn the_rectangle_of_the_front_window_is_the_one_the_driver_lists_for_it() {
    let d = dir("front-rect");
    let n = native(&d, Some(Arc::new(FakeInput::default())));
    assert_eq!(
        n.front_rect(&writer()).await,
        Some(Rect {
            x: 12,
            y: 34,
            w: 1256,
            h: 754
        })
    );
}

#[tokio::test]
async fn a_front_program_with_no_window_in_the_list_has_no_rectangle() {
    let d = dir("front-rect-none");
    let n = native(&d, Some(Arc::new(FakeInput::default())));
    let ghost = App {
        program: "ghost".into(),
        title: "Nowhere".into(),
    };
    assert_eq!(n.front_rect(&ghost).await, None);
}

#[tokio::test]
async fn a_driver_that_cannot_list_windows_gives_no_rectangle_instead_of_an_error() {
    let d = dir("front-rect-broken");
    tell_driver_broken(&d, "list_windows");
    let n = native(&d, Some(Arc::new(FakeInput::default())));
    assert_eq!(n.front_rect(&writer()).await, None);
}
