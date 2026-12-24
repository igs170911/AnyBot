//! Unit tests for `native`.

use super::*;

fn png_of(color: png::ColorType, data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, 1, 1);
    enc.set_color(color);
    enc.set_depth(png::BitDepth::Eight);
    let mut w = enc.write_header().expect("header");
    w.write_image_data(data).expect("data");
    w.finish().expect("finish");
    out
}

#[test]
fn every_png_color_type_becomes_rgba_pixels() {
    let rgb = decode_png(&png_of(png::ColorType::Rgb, &[1, 2, 3])).expect("rgb");
    assert_eq!(rgb.rgba, vec![1, 2, 3, 255]);
    let rgba = decode_png(&png_of(png::ColorType::Rgba, &[1, 2, 3, 4])).expect("rgba");
    assert_eq!(rgba.rgba, vec![1, 2, 3, 4]);
    let gray = decode_png(&png_of(png::ColorType::Grayscale, &[9])).expect("gray");
    assert_eq!(gray.rgba, vec![9, 9, 9, 255]);
    let ga = decode_png(&png_of(png::ColorType::GrayscaleAlpha, &[9, 7])).expect("ga");
    assert_eq!(ga.rgba, vec![9, 9, 9, 7]);
    assert_eq!((gray.w, gray.h), (1, 1));
    assert!(decode_png(b"not a png").is_err());
}

#[test]
fn an_indexed_picture_gets_its_colours_from_the_palette() {
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, 1, 1);
    enc.set_color(png::ColorType::Indexed);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_palette(vec![1, 2, 3]);
    let mut w = enc.write_header().expect("header");
    w.write_image_data(&[0]).expect("data");
    w.finish().expect("finish");
    let f = decode_png(&out).expect("indexed");
    assert_eq!(f.rgba, vec![1, 2, 3, 255]);
}

#[test]
fn only_enabled_elements_on_the_screen_with_a_frame_are_listed_and_a_description_names_one() {
    let state = json!({"elements": [
        {"role": "push_button", "description": "Save", "frame": {"x": 1, "y": 2, "w": 3, "h": 4}},
        {"role": "x", "label": "no frame"},
        {"role": "x", "label": "off", "frame": {"x": 5000, "y": 0, "w": 3, "h": 4}},
        {"role": "x", "label": "disabled", "enabled": false, "frame": {"x": 1, "y": 2, "w": 3, "h": 4}},
    ]});
    let list = elements_of(&state, "app", (100, 100));
    assert_eq!(list.len(), 1);
    assert_eq!(
        (list[0].name.as_str(), list[0].role.as_str()),
        ("Save", "push button")
    );
    assert!(elements_of(&json!({}), "app", (1, 1)).is_empty());
}

#[test]
fn a_program_that_puts_every_element_in_one_place_lists_none_of_those() {
    let at = |x: i32, w: i32| json!({"role": "push_button", "label": format!("b{w}"), "frame": {"x": x, "y": 0, "w": w, "h": 9}});
    let same = json!({"elements": [at(0, 10), at(0, 20), at(0, 30), at(0, 40), at(0, 50)]});
    let unpiled = |s: &Value, app| {
        let list = elements_of(s, app, (100, 100));
        let piled = crate::gather::piles(&list);
        crate::gather::unpiled(list, &piled)
    };
    assert!(unpiled(&same, "gtk4").is_empty());
    let spread = json!({"elements": [at(0, 10), at(10, 20), at(30, 30), at(50, 40), at(70, 5)]});
    assert_eq!(unpiled(&spread, "gtk3").len(), 5);
}

fn chromium_windows() -> Value {
    json!({ "windows": [
        { "app_name": "chromium", "title": "Instagram", "pid": 10, "window_id": 1, "is_on_screen": true },
        { "app_name": "chromium", "title": "Threads - Chromium", "pid": 10, "window_id": 2, "is_on_screen": true },
        { "app_name": "chromium", "title": "New Tab", "pid": 10, "window_id": 3, "is_on_screen": true },
    ] })
}

fn front(title: &str) -> App {
    App {
        program: "chromium".to_owned(),
        title: title.to_owned(),
    }
}

#[test]
fn the_window_whose_title_the_front_app_reports_wins_without_a_z_order() {
    let w = chromium_windows();
    assert_eq!(pick_window(&w, &front("Threads - Chromium")), Some((10, 2)));
    assert_eq!(pick_window(&w, &front("Instagram")), Some((10, 1)));
    // a title that only part of a window title matches still beats windows that do not contain it
    assert_eq!(pick_window(&w, &front("Threads")), Some((10, 2)));
}

#[test]
fn windows_with_the_same_title_keep_the_z_order() {
    let w = json!({ "windows": [
        { "app_name": "chromium", "title": "Same", "pid": 1, "window_id": 1, "z_index": 3 },
        { "app_name": "chromium", "title": "Same", "pid": 1, "window_id": 2, "z_index": 9 },
        { "app_name": "chromium", "title": "Other", "pid": 1, "window_id": 3, "z_index": 99 },
    ] });
    assert_eq!(pick_window(&w, &front("Same")), Some((1, 2)));
}
