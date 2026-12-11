use serde_json::json;

use super::*;

#[test]
fn only_windows_on_the_screen_with_a_size_and_a_program_are_taken() {
    let list = json!({"windows": [
        {"pid": 1, "window_id": 10, "app_name": "chromium", "title": "A", "is_on_screen": true,
         "bounds": {"x": 0, "y": 0, "width": 800, "height": 600}, "z_index": 3},
        {"pid": 2, "window_id": 20, "app_name": "anybot", "title": "other workspace", "is_on_screen": true,
         "bounds": {"x": 0, "y": 0, "width": 0, "height": 0}},
        {"pid": 3, "window_id": 30, "app_name": "code", "is_on_screen": false,
         "bounds": {"x": 0, "y": 0, "width": 100, "height": 100}},
        {"pid": null, "window_id": 40, "x": 0, "y": 0, "width": 100, "height": 100},
        {"pid": 5, "window_id": 50, "x": 5, "y": 6, "width": 70, "height": 80},
    ]});
    let got = windows_of(&list);
    assert_eq!(got.iter().map(|w| w.id).collect::<Vec<_>>(), [10, 50]);
    assert_eq!(got[0].z, Some(3));
    assert_eq!(
        got[1].rect,
        Rect {
            x: 5,
            y: 6,
            w: 70,
            h: 80
        }
    );
    assert!(windows_of(&json!({})).is_empty());
}

#[test]
fn the_window_in_front_comes_first_then_the_known_z_order() {
    let w = |id, z| Window {
        pid: 1,
        id,
        z,
        ..Window::default()
    };
    let order = stacking(
        vec![w(1, None), w(2, Some(1)), w(3, Some(7)), w(4, None)],
        (1, 2),
    );
    assert_eq!(order.iter().map(|w| w.id).collect::<Vec<_>>(), [2, 3, 1, 4]);
    assert!(stacking(vec![w(1, None)], (9, 9)).is_empty());
}

#[test]
fn the_tree_names_a_window_by_its_frame() {
    let state = json!({"elements": [
        {"role": "push button", "label": "x"},
        {"role": "frame", "label": "probe page - Chromium"},
    ]});
    assert_eq!(
        frame_name(&state, "probe page - Chromium [chromium]"),
        "probe page - Chromium"
    );
    assert_eq!(frame_name(&json!({}), "Title"), "Title");
}
