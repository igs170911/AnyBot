//! The windows behind the one in front, and a Chromium window's shadow margin (native/read.rs), over the fake driver.

use std::path::Path;
use std::sync::Arc;

use anybot_screen::{App, Backend, Rect};
use serde_json::{Value, json};

use crate::native::{FakeInput, dir, log, native};

fn window(app: &str, pid: i64, id: i64, z: i64, rect: (i32, i32, i32, i32)) -> Value {
    json!({"app_name": app, "title": format!("{app} window"), "pid": pid, "window_id": id,
        "is_on_screen": true, "z_index": z,
        "bounds": {"x": rect.0, "y": rect.1, "width": rect.2, "height": rect.3}})
}

/// What the fake driver answers to `list_windows` here: these windows, the first one the highest.
fn say_windows(d: &Path, windows: &[Value]) {
    let body = json!({"content": [{"type": "text", "text": "windows"}],
        "structuredContent": {"windows": windows}});
    assert!(std::fs::write(d.join("windows.json"), body.to_string()).is_ok());
}

fn say_button(d: &Path, label: &str, at: (i32, i32)) {
    let body = json!({"content": [{"type": "text", "text": "state"}], "structuredContent": {
        "elements": [{"role": "push_button", "label": label, "in_web_content": true,
            "frame": {"x": at.0, "y": at.1, "w": 40, "h": 20}}]}});
    assert!(std::fs::write(d.join("window_state.json"), body.to_string()).is_ok());
}

fn app(program: &str) -> App {
    App {
        program: program.into(),
        title: format!("{program} window"),
    }
}

fn state_reads(d: &Path) -> usize {
    log(d)
        .lines()
        .filter(|l| l.starts_with("get_window_state"))
        .count()
}

#[tokio::test]
async fn only_three_windows_behind_are_read_and_one_whose_part_of_the_screen_is_unchanged_is_used_again()
 {
    let d = dir("behind");
    let full = (0, 0, 1280, 800);
    say_windows(
        &d,
        &[
            window("front", 1, 11, 9, (100, 100, 300, 300)),
            window("one", 2, 22, 5, full),
            window("two", 3, 33, 4, full),
            window("three", 4, 44, 3, full),
            window("four", 5, 55, 2, full),
        ],
    );
    say_button(&d, "Go", (600, 500));
    let input = Arc::new(FakeInput {
        front: Some(app("front")),
        ..FakeInput::default()
    });
    let n = native(&d, Some(input));
    let first = n.shot().await.ok().unwrap_or_else(|| unreachable!("shot"));
    // the one in front and three behind, not the fourth
    assert_eq!(state_reads(&d), 4);
    // the first one behind covers the same spot of the others, which give no numbered element there
    let keys: Vec<&str> = first.elements.iter().map(|e| e.key.as_str()).collect();
    assert!(keys.iter().any(|k| k.starts_with("22#")), "{keys:?}");
    assert!(!keys.iter().any(|k| k.starts_with("55#")), "{keys:?}");
    // the screen did not change: only the one in front is read again
    let again = n.shot().await.ok().unwrap_or_else(|| unreachable!("shot"));
    assert_eq!(state_reads(&d), 5);
    assert_eq!(again.elements.len(), first.elements.len());
}

#[tokio::test]
async fn a_window_wholly_under_the_one_in_front_is_not_read() {
    let d = dir("behind-covered");
    say_windows(
        &d,
        &[
            window("front", 1, 11, 9, (0, 0, 1280, 800)),
            window("hidden", 2, 22, 5, (100, 100, 300, 300)),
        ],
    );
    say_button(&d, "Go", (600, 500));
    let input = Arc::new(FakeInput {
        front: Some(app("front")),
        ..FakeInput::default()
    });
    let shot = native(&d, Some(input)).shot().await.ok();
    assert_eq!(state_reads(&d), 1);
    assert!(shot.is_some_and(|s| s.elements.iter().all(|e| !e.key.starts_with("22#"))));
}

#[tokio::test]
async fn a_chromium_pages_elements_move_by_the_shadow_its_window_reports() {
    let at = |extents: Option<(i32, i32)>| async move {
        let d = dir(&format!("shadow-{extents:?}").replace(['(', ')', ' ', ','], "-"));
        say_windows(&d, &[window("chromium", 1, 11, 9, (0, 0, 1280, 800))]);
        say_button(&d, "Go", (600, 500));
        let input = Arc::new(FakeInput {
            front: Some(app("chromium")),
            extents,
            ..FakeInput::default()
        });
        let shot = native(&d, Some(input)).shot().await.ok();
        shot.and_then(|s| s.elements.into_iter().find(|e| e.name == "Go"))
            .map(|e| e.rect)
    };
    let wide = |x, y| Rect { x, y, w: 40, h: 20 };
    assert_eq!(at(None).await, Some(wide(600, 500)));
    assert_eq!(at(Some((8, 6))).await, Some(wide(592, 494)));
}

/// A driver's answer: a page of `rows` buttons 30 pixels apart, scrolled up by `up`, of which the first `walked` were
/// reached.
fn page_walked(rows: usize, up: i64, walked: usize) -> Value {
    let elements: Vec<Value> = (0..rows.min(walked))
        .map(|i| {
            let y = i64::try_from(i).unwrap_or(0) * 30 - up;
            json!({"role": "push_button", "label": format!("Buy {i}"), "in_web_content": true,
                "frame": {"x": 100, "y": y, "w": 60, "h": 20}})
        })
        .collect();
    json!({"content": [{"type": "text", "text": "state"}],
        "structuredContent": {"elements": elements, "truncated": walked < rows}})
}

// INV-screen-12: a long page scrolled down used to come back without one button of the page
#[tokio::test]
async fn what_shows_of_a_page_scrolled_down_a_long_way_is_read() {
    for (name, up) in [
        ("deep-end", 29_300),
        ("deep-middle", 15_000),
        ("deep-top", 0),
    ] {
        let d = dir(name);
        say_windows(&d, &[window("chrome", 1, 11, 9, (0, 0, 1280, 800))]);
        for (file, walked) in [
            ("window_state.json", 400),
            ("window_state_whole.json", 1000),
        ] {
            let body = page_walked(1000, up, walked).to_string();
            assert!(std::fs::write(d.join(file), body).is_ok());
        }
        let input = Arc::new(FakeInput {
            front: Some(app("chrome")),
            ..FakeInput::default()
        });
        let n = native(&d, Some(input));
        let shot = n.shot().await.ok().unwrap_or_else(|| unreachable!("shot"));
        assert!(shot.elements.len() >= 20, "{name}: {}", shot.elements.len());
        // a page at its top is read once: the deep walk takes seconds
        assert_eq!(state_reads(&d), if up == 0 { 1 } else { 2 }, "{name}");
    }
}
