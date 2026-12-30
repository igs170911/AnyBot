//! The open windows of a computer over the fake driver: listed, brought to the front, and what is scrolled out of
//! sight in the one in front; the person's own hand on that screen; programs this computer does not have.
//! native/windows.rs, native.rs and native_act.rs are tested here.

use std::path::Path;
use std::sync::Arc;

use anybot_screen::{Act, Backend, Button, Error, Input, NOTCH, Native, Turn, WindowInfo};
use proptest::prelude::*;
use serde_json::json;

use crate::native::{FakeInput, dir, log, native, writer};

/// A computer with the writer in front.
fn with_writer(d: &Path) -> (Native, Arc<FakeInput>) {
    let input = Arc::new(FakeInput {
        front: Some(writer()),
        cursor: std::sync::Mutex::new(vec![(5, 5)]),
        ..FakeInput::default()
    });
    (native(d, Some(input.clone())), input)
}

/// The file `name` the fake driver reads: what it answers, or what it cannot do.
fn tell(d: &Path, name: &str, text: &str) {
    assert!(std::fs::write(d.join(name), text).is_ok());
}

#[tokio::test]
async fn the_open_windows_are_listed_with_the_one_in_front_first_and_one_is_brought_up() {
    let d = dir("windows");
    let (n, _) = with_writer(&d);
    let listed = n.windows().await;
    let apps: Vec<&str> = listed.iter().map(|w| w.app.as_str()).collect();
    // the one put away is last
    assert_eq!(apps, ["libreoffice-writer", "code", "com.microsoft.VSCode"]);
    let marks: Vec<(bool, bool)> = listed.iter().map(|w| (w.active, w.away)).collect();
    assert_eq!(marks, [(true, false), (false, false), (false, true)]);
    assert_eq!(n.raise(&listed[1]).await, Ok(true));
    let asked = log(&d);
    let want = json!({"pid": listed[1].pid, "window_id": listed[1].id});
    assert!(asked.contains(&format!("bring_to_front {want}")), "{asked}");
}

#[tokio::test]
async fn a_driver_that_cannot_list_or_raise_windows_says_so_and_nothing_fails() {
    let d = dir("windows-broken");
    tell(&d, "tools-broken", "list_windows\nbring_to_front");
    let (n, _) = with_writer(&d);
    assert!(n.windows().await.is_empty());
    assert_eq!(n.raise(&WindowInfo::default()).await, Ok(false));
    assert!(n.beyond("Send").await.is_empty());
}

#[tokio::test]
async fn what_is_scrolled_out_of_sight_in_the_window_in_front_is_told_with_its_window() {
    let d = dir("windows-beyond");
    let element = |label: &str, y: i32, away: bool| {
        let why = if away {
            "off-screen: scroll it into view before a pixel action"
        } else {
            ""
        };
        json!({"role": "button", "label": label, "enabled": true, "description": why,
            "frame": {"x": 40, "y": y, "w": 60, "h": 20}})
    };
    let state = json!({"structuredContent": {"elements": [
        element("Save now", 100, false), element("Save later", 2400, true), element("Help", 2500, true)]}});
    tell(&d, "window_state.json", &state.to_string());
    let (n, _) = with_writer(&d);
    let below = n.beyond(" save ").await;
    assert_eq!(below.len(), 1, "{below:?}");
    assert_eq!(below[0].name, "Save later");
    assert_eq!(below[0].rect.y, 2400);
    // the window it is in, to scroll in that one
    let (w, h) = (below[0].window.w, below[0].window.h);
    assert_eq!((w, h), (1256, 754));
    assert!(n.beyond("").await.is_empty());
}

// FR-scr-15
#[tokio::test]
async fn the_persons_own_hand_goes_to_the_desktop_button_by_button() {
    let d = dir("windows-person");
    let (n, input) = with_writer(&d);
    let press = |down| Act::Press {
        at: (30, 40),
        button: Button::Middle,
        down,
        mods: vec!["ctrl".into()],
    };
    assert_eq!(n.act_by_person(press(true)).await, Ok(()));
    assert_eq!(n.act_by_person(Act::Move { at: (50, 60) }).await, Ok(()));
    assert_eq!(n.act_by_person(press(false)).await, Ok(()));
    let turn = Turn {
        dx: 0,
        dy: -200,
        fine: false,
    };
    let wheel = Act::Wheel {
        at: (50, 60),
        turn,
        mods: Vec::new(),
    };
    assert_eq!(n.act_by_person(wheel).await, Ok(()));
    let calls = input.calls();
    let sent: Vec<&str> = calls
        .iter()
        .map(String::as_str)
        .filter(|c| !c.starts_with("screen"))
        .collect();
    assert_eq!(
        sent,
        [
            "pointer (30, 40) Some((Middle, true)) mods=4",
            "pointer (50, 60) None mods=0",
            "pointer (30, 40) Some((Middle, false)) mods=4",
            "scroll (50, 60) -2",
        ]
    );
}

proptest! {
    // FR-scr-15: whole notches are turned, the way the person turned; less than a notch turns nothing, and a turn to
    // the side is not taken for one up or down on a desktop without a wheel for it
    #[test]
    fn a_wheel_turns_by_whole_notches_and_only_the_way_it_was_turned(dx in -900i32..900, dy in -900i32..900) {
        let i = FakeInput::default();
        let turn = Turn { dx, dy, fine: false };
        prop_assert_eq!(i.wheel((1, 1), turn, 0), Ok(()));
        let lines = dy / NOTCH;
        let want: Vec<String> = (lines != 0).then(|| format!("scroll (1, 1) {lines}")).into_iter().collect();
        prop_assert_eq!(i.calls(), want);
    }
}

#[tokio::test]
async fn a_key_this_desktop_cannot_keep_down_is_said_not_to_be_held() {
    let d = dir("windows-hold");
    let (n, _) = with_writer(&d);
    assert!(!n.holds("shift"));
    let hold = |key: &str| Act::Hold {
        key: key.into(),
        down: true,
    };
    let known = n.act_by_person(hold("shift")).await;
    assert!(matches!(known, Err(Error::Failed(why)) if why.contains("cannot hold")));
    let unknown = n.act_by_person(hold("no such key")).await;
    assert!(matches!(unknown, Err(Error::Failed(why)) if why.contains("unknown key")));
}

#[tokio::test]
async fn a_program_nobody_has_is_a_failure_that_names_it_and_nothing_else_is_started() {
    let d = dir("windows-no-app");
    let name = "zz-no-such-program-zz";
    tell(&d, "programs-missing", name);
    let (n, _) = with_writer(&d);
    let open = Act::OpenApp {
        name: name.into(),
        file: None,
        new_window: false,
        profile: None,
    };
    let got = n.act(open).await;
    assert!(
        matches!(&got, Err(Error::Failed(why)) if why.contains(name)),
        "{got:?}"
    );
    let asked = log(&d);
    let started = asked.lines().filter(|l| l.starts_with("launch_app"));
    assert_eq!(started.count(), 1, "{asked}");
}

#[tokio::test]
async fn no_browser_at_all_is_the_first_failure_after_every_browser_was_tried() {
    let d = dir("windows-no-browser");
    let all = [
        "google-chrome",
        "chromium",
        "chromium-browser",
        "microsoft-edge",
        "brave-browser",
        "firefox",
        "Google Chrome",
        "Chromium",
        "Microsoft Edge",
        "Brave Browser",
        "Firefox",
    ];
    tell(&d, "programs-missing", &all.join("\n"));
    let (n, _) = with_writer(&d);
    let open = Act::OpenApp {
        name: "firefox".into(),
        file: None,
        new_window: false,
        profile: None,
    };
    let got = n.act(open).await;
    assert!(
        matches!(&got, Err(Error::Failed(why)) if why.to_lowercase().contains("firefox")),
        "{got:?}"
    );
    let asked = log(&d);
    let started = asked.lines().filter(|l| l.starts_with("launch_app"));
    assert!(started.count() > 3, "{asked}");
}

/// What the driver was asked to start with, for a program opened on a page.
async fn started(name: &str, program: &str, new_window: bool) -> String {
    let d = dir(name);
    let (n, _) = with_writer(&d);
    let open = Act::OpenApp {
        name: program.into(),
        file: Some("https://example.com/".into()),
        new_window,
        profile: None,
    };
    assert_eq!(n.act(open).await, Ok(()));
    log(&d)
}

// INV-screen-11
#[tokio::test]
async fn a_page_of_the_bots_is_asked_for_in_a_window_of_its_own() {
    let own = r#"["--new-window","https://example.com/"]"#;
    let asked = started("windows-own", "google-chrome", true).await;
    assert!(asked.contains(own), "{asked}");
    let asked = started("windows-tab", "google-chrome", false).await;
    assert!(!asked.contains("--new-window"), "{asked}");
    // only a browser knows the word
    let asked = started("windows-other", "code", true).await;
    assert!(!asked.contains("--new-window"), "{asked}");
}

// INV-screen-11
#[tokio::test]
async fn a_window_is_closed_by_the_desktop_that_can_and_the_others_say_they_cannot() {
    let d = dir("windows-close");
    let window = |id| WindowInfo {
        id,
        ..WindowInfo::default()
    };
    let input = Arc::new(FakeInput {
        closes: Some(7),
        ..FakeInput::default()
    });
    let n = native(&d, Some(input));
    assert_eq!(n.close(&window(7)).await, Ok(true));
    assert_eq!(n.close(&window(8)).await, Ok(false));
    let bare = native(&dir("windows-close-bare"), None);
    assert_eq!(bare.close(&window(7)).await, Ok(false));
}
