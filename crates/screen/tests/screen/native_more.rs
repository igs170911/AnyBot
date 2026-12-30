//! More of the screen of a computer over the fake driver: text that is pasted, a browser standing in for one that
//! is not installed, a driver that cannot read the windows, and what is known of the screen without a look.
//! native.rs, native_act.rs and native_paste.rs are tested here.

use std::path::Path;
use std::sync::Arc;

use anybot_screen::{Act, App, Backend, Error, Shoot, Status};

use crate::native::{FakeInput, dir, field, log, native, writer};

fn chrome() -> App {
    App {
        program: "Google-chrome".into(),
        title: "New Tab - Google Chrome".into(),
    }
}

/// What the test says the fake driver cannot do: `lines` in the file `name` next to it.
fn tell_driver(d: &Path, name: &str, lines: &[&str]) {
    assert!(std::fs::write(d.join(name), lines.join("\n")).is_ok());
}

fn type_into_field(text: &str) -> Act {
    Act::Type {
        text: text.into(),
        into: Some(field()),
        replace: false,
    }
}

/// The lines of the driver's log that are calls of `tool`.
fn calls_of(d: &Path, tool: &str) -> Vec<String> {
    log(d)
        .lines()
        .filter(|l| l.starts_with(tool))
        .map(str::to_owned)
        .collect()
}

#[tokio::test]
async fn text_a_keyboard_has_no_keys_for_is_pasted_and_the_persons_clipboard_comes_back() {
    let d = dir("paste");
    let input = Arc::new(FakeInput {
        front: Some(chrome()),
        ..FakeInput::default()
    });
    let n = native(&d, Some(input.clone()));
    assert!(n.act(type_into_field("你好")).await.is_ok());
    if !cfg!(target_os = "linux") {
        assert_eq!(
            input.calls(),
            ["click (120, 210) Left x1 mods=0", "type 你好"]
        );
        assert!(calls_of(&d, "clipboard_write").is_empty());
        return;
    }
    // the field is clicked and the paste key pressed (ctrl+v); no character is typed key by key
    assert_eq!(
        input.calls(),
        ["click (120, 210) Left x1 mods=0", "key 4 0x76"]
    );
    // what was on the clipboard is read first, the text put there, and the person's own text put back after
    assert_eq!(calls_of(&d, "clipboard_read").len(), 1);
    assert_eq!(
        calls_of(&d, "clipboard_write"),
        [
            r#"clipboard_write {"text":"你好"}"#,
            r#"clipboard_write {"text":"mine"}"#
        ]
    );
    let l = log(&d);
    assert!(l.find("clipboard_read") < l.find("clipboard_write"), "{l}");
}

#[tokio::test]
async fn short_plain_text_and_text_for_a_terminal_is_typed_without_touching_the_clipboard() {
    let d = dir("paste-not");
    let input = Arc::new(FakeInput {
        front: Some(chrome()),
        ..FakeInput::default()
    });
    let n = native(&d, Some(input.clone()));
    assert!(n.act(type_into_field("hello")).await.is_ok());
    // typed into whatever has the focus, even long text is not pasted: a selection made before would be lost
    let long = "a".repeat(60);
    let typed = Act::Type {
        text: long.clone(),
        into: None,
        replace: false,
    };
    assert!(n.act(typed).await.is_ok());
    assert_eq!(
        input.calls(),
        [
            "click (120, 210) Left x1 mods=0".to_owned(),
            "type hello".to_owned(),
            format!("type {long}"),
        ]
    );
    assert!(!log(&d).contains("clipboard"), "{}", log(&d));
}

#[tokio::test]
async fn the_persons_clipboard_comes_back_when_the_field_could_not_be_reached() {
    let d = dir("paste-unreached");
    let input = Arc::new(FakeInput {
        front: Some(chrome()),
        no_click: true,
        ..FakeInput::default()
    });
    let n = native(&d, Some(input.clone()));
    let r = n.act(type_into_field("你好")).await;
    assert!(matches!(r, Err(Error::Failed(why)) if why == "no click"));
    // nothing was pasted or typed, and the clipboard holds the person's text again
    assert!(input.calls().is_empty(), "{:?}", input.calls());
    if !cfg!(target_os = "linux") {
        assert!(calls_of(&d, "clipboard_write").is_empty());
        return;
    }
    assert_eq!(
        calls_of(&d, "clipboard_write").last().map(String::as_str),
        Some(r#"clipboard_write {"text":"mine"}"#)
    );
}

#[tokio::test]
async fn a_clipboard_that_cannot_be_filled_leaves_the_text_to_be_typed() {
    let d = dir("paste-broken");
    tell_driver(&d, "tools-broken", &["clipboard_write"]);
    let input = Arc::new(FakeInput {
        front: Some(chrome()),
        ..FakeInput::default()
    });
    let n = native(&d, Some(input.clone()));
    assert!(n.act(type_into_field("你好")).await.is_ok());
    assert_eq!(
        input.calls(),
        ["click (120, 210) Left x1 mods=0", "type 你好"]
    );
}

#[tokio::test]
async fn a_browser_that_is_not_installed_is_replaced_by_the_first_one_that_is() {
    let d = dir("browser-other");
    let names = if cfg!(target_os = "macos") {
        ["Firefox", "Google Chrome", "Chromium"]
    } else {
        ["firefox", "google-chrome", "chromium"]
    };
    tell_driver(&d, "programs-missing", &names[..2]);
    let input = Arc::new(FakeInput::default());
    let n = native(&d, Some(input.clone()));
    let open = |name: &str| Act::OpenApp {
        name: name.into(),
        file: Some("https://example.com".into()),
        new_window: false,
        profile: None,
    };
    assert!(n.act(open("firefox")).await.is_ok());
    let launched = calls_of(&d, "launch_app");
    // the one asked for, then the others in order until one starts; the page goes along
    assert_eq!(launched.len(), 3, "{launched:?}");
    for (call, name) in launched.iter().zip(names) {
        assert!(call.contains(&format!(r#""name":"{name}""#)), "{call}");
    }
    assert!(launched[2].contains(r#""additional_arguments":["https://example.com"]"#));
    // opening a program presses nothing
    assert!(input.calls().is_empty());
}

#[tokio::test]
async fn with_no_browser_at_all_the_failure_names_the_one_asked_for() {
    let d = dir("browser-none");
    let names = if cfg!(target_os = "macos") {
        "Google Chrome|Chromium|Microsoft Edge|Brave Browser|Firefox|gimp"
    } else {
        "google-chrome|chromium|chromium-browser|microsoft-edge|brave-browser|firefox|gimp"
    };
    let missing: Vec<_> = names.split('|').collect();
    tell_driver(&d, "programs-missing", &missing);
    let n = native(&d, None);
    let open = |name: &str| Act::OpenApp {
        name: name.into(),
        file: None,
        new_window: false,
        profile: None,
    };
    let r = n.act(open("chromium")).await;
    assert!(matches!(r, Err(Error::Failed(why)) if why.to_lowercase().contains("'chromium'")));
    assert_eq!(calls_of(&d, "launch_app").len(), missing.len() - 1);
    // a program that is not a browser has no stand-in; nothing installed fits it either (#699)
    let r = n.act(open("gimp")).await;
    assert!(matches!(r, Err(Error::Failed(why)) if why.contains("gimp")));
    assert_eq!(calls_of(&d, "launch_app").len(), missing.len());
}

#[tokio::test]
async fn where_the_driver_types_a_replaced_field_is_clicked_and_selected_first() {
    let d = dir("driver-replace");
    let n = native(&d, None);
    let typed = Act::Type {
        text: "new".into(),
        into: Some(field()),
        replace: true,
    };
    assert!(n.act(typed).await.is_ok());
    let l = log(&d);
    let lines: Vec<&str> = l.lines().filter(|l| !l.starts_with("telemetry")).collect();
    assert_eq!(lines.len(), 3, "{l}");
    assert!(lines[0].starts_with("click ") && lines[0].contains(r#""x":120"#));
    let held = if cfg!(target_os = "macos") {
        "cmd"
    } else {
        "ctrl"
    };
    assert!(lines[1].starts_with("press_key ") && lines[1].contains(r#""key":"a""#));
    assert!(lines[1].contains(&format!(r#""modifiers":["{held}"]"#)));
    assert!(lines[2].starts_with("type_text ") && lines[2].contains(r#""text":"new""#));
    assert!(lines[2].contains(r#""x":120"#) && lines[2].contains(r#""y":210"#));
    // replacing what has the focus selects it without a click
    let typed = Act::Type {
        text: "again".into(),
        into: None,
        replace: true,
    };
    assert!(n.act(typed).await.is_ok());
    assert_eq!(calls_of(&d, "click").len(), 1);
    assert_eq!(calls_of(&d, "press_key").len(), 2);
    // a drag goes to the driver from and to the points given
    let drag = Act::Drag {
        from: (1, 2),
        to: (3, 4),
    };
    assert!(n.act(drag).await.is_ok());
    let drags = calls_of(&d, "drag");
    assert!(drags[0].contains(r#""from_x":1"#) && drags[0].contains(r#""to_y":4"#));
}

#[tokio::test]
async fn a_look_whose_elements_cannot_be_read_is_still_a_picture_of_the_program_in_front() {
    // the window in front is not in the driver's list
    let d = dir("elements-unlisted");
    let unknown = App {
        program: "some-other-program".into(),
        title: String::new(),
    };
    let input = Arc::new(FakeInput {
        front: Some(unknown.clone()),
        ..FakeInput::default()
    });
    let shot = native(&d, Some(input)).shot().await;
    let shot = shot.unwrap_or_else(|_| unreachable!("shot"));
    assert_eq!(shot.front, unknown);
    assert!(shot.elements.is_empty());
    assert!(!log(&d).contains("get_window_state"));
    // the driver cannot read the window's elements
    let d = dir("elements-broken");
    tell_driver(&d, "tools-broken", &["get_window_state"]);
    let input = Arc::new(FakeInput {
        front: Some(writer()),
        ..FakeInput::default()
    });
    let shot = native(&d, Some(input)).shot().await;
    let shot = shot.unwrap_or_else(|_| unreachable!("shot"));
    assert_eq!((shot.frame.w, shot.front), (1280, writer()));
    assert!(shot.elements.is_empty());
    assert!(log(&d).contains("get_window_state"));
    // the driver cannot list the windows at all, and the desktop itself says what is in front
    let d = dir("elements-no-list");
    tell_driver(&d, "tools-broken", &["list_windows"]);
    let input = Arc::new(FakeInput {
        front: Some(writer()),
        ..FakeInput::default()
    });
    let n = native(&d, Some(input));
    let shot = n.shot().await;
    let shot = shot.unwrap_or_else(|_| unreachable!("shot"));
    assert_eq!(shot.front, writer());
    assert!(shot.elements.is_empty());
    // such a driver is not ready, and says why
    let Status::NotReady(why) = n.status().await else {
        unreachable!("ready");
    };
    assert_eq!(why.code, "driver_failed");
    assert_eq!(why.params["why"], "cua-driver: broken");
}

#[tokio::test]
async fn the_size_of_the_live_picture_is_known_once_the_screen_was_seen_or_told() {
    let d = dir("live-size");
    let n = native(&d, None);
    // before any look nothing is known
    assert_eq!(n.live_size().await, None);
    assert!(n.live().await.is_ok());
    assert_eq!(n.live_size().await, Some((1280, 800)));
    // a desktop of our own is made in a size we chose: known from the start, and our input is told
    let d = dir("live-sized");
    let input = Arc::new(FakeInput::default());
    let n = native(&d, Some(input.clone())).sized(1024, 768);
    assert_eq!(n.live_size().await, Some((1024, 768)));
    assert_eq!(input.calls(), ["screen 1024x768"]);
    assert_eq!(n.presser(), "fake");
    assert!(log(&d).is_empty());
    // without input of our own the driver presses
    let n = native(&dir("live-sized-driver"), None).sized(640, 480);
    assert_eq!(n.live_size().await, Some((640, 480)));
    assert_eq!(n.presser(), "cua");
}

/// A quick look that never works.
struct Blind;

impl Shoot for Blind {
    fn name(&self) -> &'static str {
        "blind"
    }
    fn shoot(&self) -> anybot_screen::Result<anybot_screen::Frame> {
        Err(Error::Failed("blind".into()))
    }
}

#[tokio::test]
async fn a_quick_look_that_fails_is_covered_by_the_drivers_screenshot() {
    let d = dir("live-blind");
    let n = native(&d, None)
        .sized(1280, 800)
        .with_shooter(Some(Arc::new(Blind)));
    let f = n.live().await.ok();
    assert_eq!(f.map(|f| (f.w, f.h)), Some((1280, 800)));
    assert_eq!(calls_of(&d, "get_desktop_state").len(), 1);
}

// FR-scr-24
#[tokio::test]
async fn a_missing_system_permission_is_the_reason_until_it_is_given_and_checked_again() {
    let d = dir("permission");
    let n = native(&d, None).checking_permissions(true);
    assert_eq!(n.status().await, Status::Ready);
    assert!(std::fs::write(d.join("permissions-missing"), "").is_ok());
    // on a Mac, checking again also opens the page with the switch: not from a test
    let mut statuses = vec![n.status().await];
    if !cfg!(target_os = "macos") {
        statuses.push(n.recheck().await);
    }
    for status in statuses {
        let Status::NotReady(why) = status else {
            unreachable!("ready without the permission");
        };
        assert_eq!(why.code, "mac_permission");
        assert_eq!(why.params["missing"][0], "screen_recording");
    }
    // the user switched it on: checking again asks a driver started anew
    assert!(std::fs::remove_file(d.join("permissions-missing")).is_ok());
    assert_eq!(n.recheck().await, Status::Ready);
    // a screen that does not check them never asks the driver about them
    let d = dir("permission-unchecked");
    assert!(std::fs::write(d.join("permissions-missing"), "").is_ok());
    assert_eq!(native(&d, None).status().await, Status::Ready);
    assert!(!log(&d).contains("check_permissions"));
}

// #698: a window behind that gave no elements is not asked again on the next look (each read of one costs time)
#[tokio::test]
async fn a_window_behind_that_gave_nothing_is_not_read_again_on_the_next_look() {
    let d = dir("behind-kept");
    let input = Arc::new(FakeInput {
        front: Some(writer()),
        ..FakeInput::default()
    });
    let n = native(&d, Some(input));
    assert!(n.shot().await.is_ok());
    assert!(n.shot().await.is_ok());
    let reads = |id: &str| {
        log(&d)
            .lines()
            .filter(|l| l.starts_with("get_window_state") && l.contains(id))
            .count()
    };
    assert_eq!(reads("107907950088672"), 2, "the one in front, each time");
    // the one behind lies wholly under the one in front, whose elements are not numbered whatever they are (INV-screen-3):
    // it is not read at all (it was read once, to find it gave nothing, before M6-polish.2)
    assert_eq!(reads("107907976138976"), 0, "wholly covered: never read");
}

// #698: a field whose text the driver did not give is looked up in the desktop's tree; with no desktop to ask it stays
// empty (never a guess)
#[tokio::test]
async fn a_field_the_driver_gave_no_text_for_stays_empty_without_a_desktop_tree() {
    let d = dir("field-no-tree");
    let mut state: serde_json::Value =
        serde_json::from_str(include_str!("../fixtures/cua/window_state.json")).unwrap_or_default();
    if let Some(list) = state["structuredContent"]["elements"].as_array_mut() {
        list.push(serde_json::json!({"actions": ["click"], "depth": 3, "element_index": 999,
            "element_token": "s00000001:999", "enabled": true, "frame": {"h": 20, "w": 120, "x": 10, "y": 10},
            "label": "Name", "role": "entry"}));
    }
    assert!(std::fs::write(d.join("window_state.json"), state.to_string()).is_ok());
    let input = Arc::new(FakeInput {
        front: Some(writer()),
        ..FakeInput::default()
    });
    let shot = native(&d, Some(input)).shot().await.ok();
    let name = shot.map(|s| {
        s.elements
            .iter()
            .any(|e| e.name == "Name" && e.value.is_empty())
    });
    assert_eq!(name, Some(true));
}

#[tokio::test]
async fn multiline_chinese_pastes_line_by_line_with_return_and_restores_clipboard() {
    let d = dir("paste-multiline");
    let input = Arc::new(FakeInput {
        front: Some(writer()),
        ..FakeInput::default()
    });
    let target = field();
    let n = native(&d, Some(input.clone()));
    assert!(
        n.act(Act::Type {
            text: "第一行\n第二行".to_owned(),
            into: Some(target.clone()),
            replace: false,
        })
        .await
        .is_ok()
    );
    let calls = input.calls();
    if !cfg!(target_os = "linux") {
        assert!(
            calls.iter().any(|c| c == "type 第一行\n第二行"),
            "{calls:?}"
        );
        assert!(calls_of(&d, "clipboard_write").is_empty());
        return;
    }
    assert!(calls.iter().filter(|c| c.starts_with("key ")).count() >= 3);
    let l = log(&d);
    assert!(l.contains("clipboard_write") && l.contains("第二行"));

    // Leading newline skips clipboard write for the empty first line and still sends Return
    assert!(
        n.act(Act::Type {
            text: "\n第三行".to_owned(),
            into: Some(target),
            replace: false,
        })
        .await
        .is_ok()
    );
    assert!(log(&d).contains("第三行"));
}

#[tokio::test]
async fn scroll_left_and_right_dispatch_horizontal_scroll() {
    let d = dir("scroll-horiz");
    let input = Arc::new(FakeInput {
        front: Some(writer()),
        ..FakeInput::default()
    });
    let n = native(&d, Some(input.clone()));
    for lines in [-3, 3] {
        assert!(
            n.act(Act::ScrollHorizontal {
                at: (100, 100),
                lines,
            })
            .await
            .is_ok()
        );
    }

    // Without our own Input, horizontal scroll falls back to the driver
    let d2 = dir("scroll-horiz-cua");
    let n2 = native(&d2, None);
    assert!(
        n2.act(Act::ScrollHorizontal {
            at: (100, 100),
            lines: -2,
        })
        .await
        .is_ok()
    );
    assert!(log(&d2).contains("scroll"));
}
