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

fn window_at(id: i64, x: i32, w: i32) -> Window {
    Window {
        pid: id,
        id,
        rect: Rect { x, y: 0, w, h: 100 },
        ..Window::default()
    }
}

#[test]
fn a_window_behind_is_used_again_only_while_its_part_of_the_screen_is_unchanged() {
    let then = Frame::new(400, 100, [10, 10, 10, 255]);
    let back = window_at(2, 200, 200);
    let el = Element {
        key: "2#app|push button|OK|1".into(),
        role: "push button".into(),
        name: "OK".into(),
        ..Element::default()
    };
    let left = Rect {
        x: 0,
        y: 0,
        w: 150,
        h: 100,
    };
    let mut cache = Behind::default();
    assert_eq!(cache.kept(&back, &then, left), None, "nothing was read yet");
    let reads = [Read {
        window: back.clone(),
        elements: vec![el.clone()],
    }];
    cache.remember(then.clone(), &reads);
    assert_eq!(cache.kept(&back, &then, left), Some(vec![el.clone()]));
    // the window in front (left half) changed: the one behind is still what was read
    let mut front_moved = then.clone();
    front_moved.fill(
        Rect {
            x: 0,
            y: 0,
            w: 150,
            h: 100,
        },
        [200, 0, 0, 255],
    );
    assert_eq!(cache.kept(&back, &front_moved, left), Some(vec![el]));
    // its own part changed, or it moved: read again
    let mut changed = then.clone();
    changed.fill(
        Rect {
            x: 250,
            y: 20,
            w: 60,
            h: 40,
        },
        [0, 200, 0, 255],
    );
    assert_eq!(cache.kept(&back, &changed, left), None);
    assert_eq!(cache.kept(&window_at(2, 190, 200), &then, left), None);
    assert_eq!(cache.kept(&window_at(3, 200, 200), &then, left), None);
}

// INV-screen-3
#[test]
fn what_goes_on_under_the_window_in_front_does_not_make_a_window_behind_read_again() {
    let then = Frame::new(400, 100, [10, 10, 10, 255]);
    // the window behind is the right 250 pixels; the one in front covers its left 100 of them
    let back = window_at(2, 150, 250);
    let cover = Rect {
        x: 0,
        y: 0,
        w: 250,
        h: 100,
    };
    let mut cache = Behind::default();
    cache.remember(
        then.clone(),
        &[Read {
            window: back.clone(),
            elements: Vec::new(),
        }],
    );
    let mut under = then.clone();
    under.fill(
        Rect {
            x: 160,
            y: 10,
            w: 60,
            h: 60,
        },
        [200, 0, 0, 255],
    );
    assert!(
        cache.kept(&back, &under, cover).is_some(),
        "under the cover"
    );
    let mut shown = then;
    shown.fill(
        Rect {
            x: 300,
            y: 10,
            w: 60,
            h: 60,
        },
        [200, 0, 0, 255],
    );
    assert!(
        cache.kept(&back, &shown, cover).is_none(),
        "in the part that shows"
    );
}

#[test]
fn a_window_that_gave_nothing_is_left_alone_for_a_while() {
    let mut cache = Behind::default();
    let term = window_at(7, 0, 100);
    assert!(!cache.barren(&term));
    cache.found_barren(&term);
    assert!(cache.barren(&term));
    assert!(!cache.barren(&window_at(8, 0, 100)));
}

#[test]
fn an_element_running_past_its_window_is_pressed_in_the_part_that_shows() {
    let window = Rect {
        x: 640,
        y: 400,
        w: 640,
        h: 390,
    };
    let el = |x, y, w, h| Element {
        rect: Rect { x, y, w, h },
        ..Element::default()
    };
    // the sign-up button half under the bottom of a small window, one inside, one in a menu opened past the window
    let mut list = vec![
        el(700, 775, 80, 30),
        el(700, 500, 80, 30),
        el(100, 100, 50, 20),
    ];
    clip(&mut list, window);
    assert_eq!(
        list[0].rect,
        Rect {
            x: 700,
            y: 775,
            w: 80,
            h: 15
        }
    );
    assert!(window.contains(list[0].rect.center().0, list[0].rect.center().1));
    assert_eq!(
        list[1].rect,
        Rect {
            x: 700,
            y: 500,
            w: 80,
            h: 30
        }
    );
    assert_eq!(
        list[2].rect,
        Rect {
            x: 100,
            y: 100,
            w: 50,
            h: 20
        }
    );
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn a_look_switches_the_accessibility_tree_on_before_any_field_is_read() {
    let cua = Cua::new(std::path::PathBuf::from("/nonexistent/cua-driver")).with_env(vec![(
        "DBUS_SESSION_BUS_ADDRESS".to_owned(),
        "unix:path=/nonexistent/bus".to_owned(),
    )]);
    let native = Native::new(cua, None, std::env::temp_dir()).reading_fields();
    let front = App {
        program: "Thunar".to_owned(),
        title: "scratch".to_owned(),
    };
    let _ = native
        .elements(&front, &Frame::new(4, 4, [0, 0, 0, 255]))
        .await;
    assert!(native.a11y.lock().await.tried.is_some());
    // INV-post-3: looked for and not there, which is told as the reason nothing can be read
    assert!(native.accessibility_missing().await);
}

proptest::proptest! {
    #[test]
    fn shift_web_content_only_moves_web_elements_by_negative_extents(
        wx in 50i32..1500,
        wy in 50i32..900,
        dx in 0i32..40,
        dy in 0i32..40,
    ) {
        let mut state = json!({"elements": [
            {"role": "push button", "label": "Close", "frame": {"x": wx, "y": wy, "w": 30, "h": 30}},
            {"role": "link", "label": "Go", "in_web_content": true, "frame": {"x": wx, "y": wy, "w": 80, "h": 20}},
        ]});
        shift_web_content(&mut state, (dx, dy));
        let els = state["elements"].as_array().unwrap();
        assert_eq!(els[0]["frame"]["x"].as_f64().unwrap() as i32, wx);
        assert_eq!(els[0]["frame"]["y"].as_f64().unwrap() as i32, wy);
        assert_eq!(els[1]["frame"]["x"].as_f64().unwrap() as i32, wx - dx);
        assert_eq!(els[1]["frame"]["y"].as_f64().unwrap() as i32, wy - dy);
    }
}

#[test]
fn chromium_detection_matches_chromium_browsers_only() {
    assert!(is_chromium("Google-chrome"));
    assert!(is_chromium("chromium"));
    assert!(is_chromium("Brave-browser"));
    assert!(!is_chromium("firefox"));
    assert!(!is_chromium("Thunar"));
}

#[test]
fn a_page_is_shifted_by_the_shadow_margin_and_only_what_is_in_the_page() {
    let state = || {
        json!({"elements": [
            {"label": "tab", "frame": {"x": 10.0, "y": 20.0}},
            {"label": "link", "in_web_content": true, "frame": {"x": 100.0, "y": 200.0}},
            {"label": "no frame", "in_web_content": true},
            {"label": "half", "in_web_content": true, "frame": {"w": 5}},
        ]})
    };
    let mut shifted = state();
    shift_web_content(&mut shifted, (8, 6));
    let list = &shifted["elements"];
    assert_eq!(list[0]["frame"]["x"], 10.0);
    assert_eq!(
        (
            list[1]["frame"]["x"].as_f64(),
            list[1]["frame"]["y"].as_f64()
        ),
        (Some(92.0), Some(194.0))
    );
    assert!(list[2].get("frame").is_none());
    assert!(list[3]["frame"].get("x").is_none());
    // no margin, or no list at all: nothing changes
    let mut same = state();
    shift_web_content(&mut same, (0, 0));
    assert_eq!(same, state());
    let mut none = json!({"windows": []});
    shift_web_content(&mut none, (8, 6));
    assert_eq!(none, json!({"windows": []}));
}

// INV-screen-1
#[test]
fn a_name_is_not_found_at_the_spot_where_the_program_piled_everything() {
    let window = Window {
        id: 7,
        rect: Rect {
            x: 275,
            y: 175,
            w: 890,
            h: 550,
        },
        ..Window::default()
    };
    let at = |x: i32, name: &str| json!({"role": "grid cell", "label": name, "frame": {"x": x, "y": 0, "w": 144, "h": 131}});
    let state = json!({"elements": [at(0, "note.txt"), at(300, "note.txt copy")]});
    let found = |piled: &HashSet<(i32, i32)>| {
        let list = named_in(&state, "nautilus", &window, "note", (1440, 900), piled);
        list.into_iter().map(|e| e.name).collect::<Vec<_>>()
    };
    assert_eq!(found(&HashSet::from([(0, 0)])), ["note.txt copy"]);
    assert_eq!(found(&HashSet::new()).len(), 2);
}
