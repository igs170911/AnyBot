//! The edges of the driver connection, the quick picture and the driver's own input (cua.rs, native.rs, native_act.rs).

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use anybot_screen::{
    Act, App, Backend, Button, Cua, Error, Frame, Input, Native, Raw, Result, Shoot,
};

fn dir(name: &str) -> PathBuf {
    let d = anybot_store::scratch::path("screen-tests", &format!("more-{name}"));
    assert!(std::fs::create_dir_all(&d).is_ok());
    d
}

fn driver(d: &Path) -> PathBuf {
    let exe = d.join("cua-driver");
    assert!(std::fs::hard_link(env!("CARGO_BIN_EXE_fake_cua_driver"), &exe).is_ok());
    exe
}

fn log(d: &Path) -> String {
    std::fs::read_to_string(d.join("cua-driver.log")).unwrap_or_default()
}

/// The driver's own usage reports are turned off once, not on every re-open (#A).
#[tokio::test]
async fn telemetry_is_disabled_once_across_reopens() {
    let d = dir("telemetry");
    let cua = Cua::new(driver(&d));
    assert!(
        cua.call("list_windows", serde_json::json!({}))
            .await
            .is_ok()
    );
    cua.close().await;
    assert!(
        cua.call("list_windows", serde_json::json!({}))
            .await
            .is_ok()
    );
    let log = log(&d);
    let n = log.lines().filter(|l| l.starts_with("telemetry ")).count();
    assert_eq!(n, 1, "{log}");
}

#[tokio::test]
async fn the_connection_survives_noise_and_comes_back_after_the_driver_dies() {
    let d = dir("cua");
    let cua = Cua::new(driver(&d)).with_env(vec![("A".into(), "b".into())]);
    assert!(cua.exe().ends_with("cua-driver"));
    assert!(cua.call("junk", serde_json::json!({})).await.is_ok());
    let e = cua.call("rpcerr", serde_json::json!({})).await;
    assert!(matches!(e, Err(Error::Failed(w)) if w.contains("boom")));
    let e = cua.call("die", serde_json::json!({})).await;
    assert!(matches!(e, Err(Error::Failed(w)) if w.contains("ended")));
    // the next call opens the driver again
    assert!(
        cua.call("list_windows", serde_json::json!({}))
            .await
            .is_ok()
    );
    let calls = cua.take_calls();
    assert_eq!(calls.len(), 4);
    assert!(cua.take_calls().is_empty());
    cua.close().await;
    assert!(
        cua.call("list_windows", serde_json::json!({}))
            .await
            .is_ok()
    );
}

struct Quick(Mutex<Vec<Result<Frame>>>);

impl Shoot for Quick {
    fn name(&self) -> &'static str {
        "quick"
    }
    fn shoot(&self) -> Result<Frame> {
        let mut v = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if v.is_empty() {
            return Err(Error::Failed("gone".into()));
        }
        v.remove(0)
    }
}

#[tokio::test]
async fn the_quick_picture_is_used_once_the_screen_size_is_known_and_the_driver_covers_for_it() {
    let d = dir("quick");
    let quick = Arc::new(Quick(Mutex::new(vec![
        Ok(Frame::new(1280, 800, [1, 2, 3, 255])),
        Ok(Frame::new(640, 400, [9, 9, 9, 255])),
        Err(Error::Failed("no".into())),
    ])));
    let n = Native::new(Cua::new(driver(&d)), None, d.join("shots")).with_shooter(Some(quick));
    // the size is not known yet: the driver's own screenshot
    let first = n.live().await.ok();
    assert_eq!(first.map(|f| (f.w, f.h)), Some((1280, 800)));
    assert!(log(&d).contains("get_desktop_state"));
    let same = n.live().await.ok();
    assert_eq!(same.map(|f| f.rgba[0]), Some(1));
    let scaled = n.live().await.ok();
    assert_eq!(scaled.map(|f| (f.w, f.h, f.rgba[0])), Some((1280, 800, 9)));
    // the quick one failed: the driver's screenshot instead
    let back = n.live().await.ok();
    assert_eq!(back.map(|f| f.w), Some(1280));
    assert!(n.take_pressed().is_empty());
}

/// Gives what it is told to, as a desktop that knows when it was drawn on.
struct Knows(Mutex<Vec<Result<Option<Raw>>>>);

impl Shoot for Knows {
    fn name(&self) -> &'static str {
        "knows"
    }
    fn shoot(&self) -> Result<Frame> {
        Err(Error::Failed("only looks".into()))
    }
    fn look(&self, _: Duration) -> Result<Option<Raw>> {
        let mut v = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        v.remove(0)
    }
}

// FR-scr-14
#[tokio::test]
async fn the_live_video_gets_the_screen_in_its_own_size_and_nothing_when_nothing_changed() {
    let d = dir("own-size");
    let big = Raw::from(Frame::new(2560, 1600, [9, 9, 9, 255]));
    let knows = Arc::new(Knows(Mutex::new(vec![
        Ok(Some(big.clone())),
        Ok(None),
        Err(Error::Failed("no".into())),
        Err(Error::Gone("ended".into())),
    ])));
    let n = Native::new(Cua::new(driver(&d)), None, d.join("shots")).with_shooter(Some(knows));
    let wait = Duration::from_millis(5);
    // the size is not known yet: the driver's own screenshot
    let first = n.look(wait).await.ok().flatten();
    assert_eq!(first.map(|r| (r.w, r.h)), Some((1280, 800)));
    assert_eq!(n.look(wait).await.ok(), Some(Some(big)));
    assert_eq!(n.look(wait).await.ok(), Some(None));
    let covered = n.look(wait).await.ok().flatten();
    assert_eq!(covered.map(|r| r.w), Some(1280));
    assert!(matches!(n.look(wait).await, Err(Error::Gone(_))));
}

/// A desktop whose video cannot be read, and that keeps memory for every screenshot.
struct Dear(Duration);

impl Shoot for Dear {
    fn name(&self) -> &'static str {
        "dear"
    }
    fn shoot(&self) -> Result<Frame> {
        Err(Error::Failed("no video".into()))
    }
    fn apart(&self) -> Duration {
        self.0
    }
}

// INV-live-12: 12-29, an open live view took eleven screenshots a second until the desktop ran out of memory
#[tokio::test]
async fn the_live_view_of_a_desktop_that_pays_for_every_screenshot_takes_few_of_them() {
    let d = dir("dear");
    let apart = Duration::from_millis(400);
    let n = Native::new(Cua::new(driver(&d)), None, d.join("shots"))
        .sized(1280, 800)
        .with_shooter(Some(Arc::new(Dear(apart))));
    let shots = || log(&d).matches("get_desktop_state").count();
    let began = std::time::Instant::now();
    let (mut looks, mut given) = (0, 0);
    while began.elapsed() < Duration::from_millis(1500) {
        // as the video asks: mostly for a change, now and then for the screen of now
        let wait = Duration::from_millis(if looks % 10 == 9 { 0 } else { 5 });
        let got = n.look(wait).await.ok().flatten();
        assert!(
            got.is_some() || !wait.is_zero(),
            "nothing for the screen of now"
        );
        given += usize::from(got.is_some());
        looks += 1;
    }
    let most = (began.elapsed().as_millis() / apart.as_millis()) as usize + 1;
    assert_eq!(shots(), given);
    assert!(
        (2..=most).contains(&shots()),
        "{} of at most {most}",
        shots()
    );
    // a Bot's own look is not held back
    assert!(n.live().await.is_ok() && n.live().await.is_ok());
    assert_eq!(shots(), given + 2);
}

// FR-scr-5
#[tokio::test]
async fn a_quick_picture_just_taken_is_the_picture_of_a_full_look_when_it_has_the_screens_size() {
    let d = dir("shot-of");
    let quick = Arc::new(Quick(Mutex::new(vec![Ok(Frame::new(
        1280,
        800,
        [1, 2, 3, 255],
    ))])));
    let n = Native::new(Cua::new(driver(&d)), None, d.join("shots")).with_shooter(Some(quick));
    // before the size is known, or in another size, the backend takes its own picture
    let own = n.shot_of(Frame::new(1280, 800, [7, 7, 7, 255])).await.ok();
    assert_eq!(
        own.map(|s| (s.frame.w, s.frame.rgba[0] == 7)),
        Some((1280, false))
    );
    let other = n.shot_of(Frame::new(10, 10, [7, 7, 7, 255])).await.ok();
    assert_eq!(other.map(|s| (s.frame.w, s.frame.rgba[0])), Some((1280, 1)));
    let given = n.shot_of(Frame::new(1280, 800, [7, 7, 7, 255])).await.ok();
    assert_eq!(given.as_ref().map(|s| s.frame.rgba[0]), Some(7));
    assert!(given.is_some_and(|s| !s.elements.is_empty()));
}

#[tokio::test]
async fn on_a_mac_the_driver_presses_everything_in_the_screens_pixels() {
    let d = dir("driver");
    let n = Native::new(Cua::new(driver(&d)), None, d.join("shots"));
    let click = Act::Click {
        at: (5, 6),
        element: None,
        right: true,
        double: true,
        mods: vec!["cmd".into()],
    };
    let acts = [
        click,
        // a one-line field: clicked, its text selected, then typed over
        Act::Type {
            text: "hi".into(),
            into: Some(anybot_screen::Element::default()),
            replace: true,
        },
        Act::Key {
            combo: "cmd+shift+s".into(),
        },
        Act::Scroll {
            at: (1, 2),
            lines: 99,
        },
        Act::Drag {
            from: (1, 2),
            to: (3, 4),
        },
        Act::Move { at: (1, 1) },
        Act::Press {
            at: (1, 1),
            button: Button::Left,
            down: true,
            mods: vec![],
        },
        Act::Press {
            at: (2, 2),
            button: Button::Right,
            down: false,
            mods: vec![],
        },
        Act::OpenApp {
            name: "calc".into(),
            file: Some("/x/y.ods".into()),
            new_window: false,
            profile: None,
        },
        // a slow program is handed off; the driver could not confirm its window in time
        Act::OpenApp {
            name: "slow".into(),
            file: None,
            new_window: false,
            profile: None,
        },
    ];
    for a in acts {
        assert!(n.act(a).await.is_ok());
    }
    let said = log(&d);
    for want in [
        "click",
        "\"button\":\"right\"",
        "\"count\":2",
        "press_key",
        "\"modifiers\":[\"cmd\",\"shift\"]",
        "\"direction\":\"down\",\"scope\":\"desktop\"",
        "\"amount\":50",
        "drag",
        "launch_app",
        "/x/y.ods",
        "\"key\":\"a\"",
        "type_text",
    ] {
        assert!(said.contains(want), "{want} in {said}");
    }
}

#[tokio::test]
async fn on_a_mac_what_the_driver_refused_or_could_not_do_is_a_failure() {
    let d = dir("driver-refuses");
    let n = Native::new(Cua::new(driver(&d)), None, d.join("shots"));
    let bad = n
        .act(Act::OpenApp {
            name: "bad".into(),
            file: None,
            new_window: false,
            profile: None,
        })
        .await;
    assert!(matches!(bad, Err(Error::Failed(_))));
    let typed = n
        .act(Act::Type {
            text: "refuse".into(),
            into: Some(anybot_screen::Element::default()),
            replace: false,
        })
        .await;
    assert!(matches!(typed, Err(Error::Failed(w)) if w.contains("refused")));
}

#[derive(Default)]
struct Pointer {
    at: Mutex<Option<(i32, i32)>>,
}

impl Input for Pointer {
    fn name(&self) -> &'static str {
        "pointer"
    }
    fn set_screen(&self, _: i32, _: i32) {}
    fn click(&self, _: (i32, i32), _: Button, _: u8, _: u32) -> Result<()> {
        Ok(())
    }
    fn type_text(&self, _: &str) -> Result<()> {
        Ok(())
    }
    fn key(&self, _: u32, _: u32) -> Result<()> {
        Ok(())
    }
    fn scroll(&self, _: (i32, i32), _: i32) -> Result<()> {
        Ok(())
    }
    fn pointer(&self, _: (i32, i32), _: Option<(Button, bool)>, _: u32) -> Result<()> {
        Ok(())
    }
    fn drag(&self, _: (i32, i32), _: (i32, i32)) -> Result<()> {
        Ok(())
    }
    fn cursor(&self) -> Option<(i32, i32)> {
        *self.at.lock().unwrap_or_else(PoisonError::into_inner)
    }
    fn front(&self) -> Option<App> {
        None
    }
}

#[tokio::test]
async fn the_pointer_is_checked_against_where_our_own_input_left_it() {
    let d = dir("left");
    let pointer = Arc::new(Pointer::default());
    let n = Native::new(Cua::new(driver(&d)), Some(pointer.clone()), d.join("shots"));
    let press = |at| Act::Press {
        at,
        button: Button::Left,
        down: false,
        mods: vec![],
    };
    // nothing known about the pointer: nobody is seen moving it
    assert!(n.act(press((10, 10))).await.is_ok());
    // it is where it was left (to within a pixel or two): go on
    *pointer.at.lock().unwrap_or_else(PoisonError::into_inner) = Some((11, 10));
    assert!(n.act(press((20, 20))).await.is_ok());
    // it is somewhere else but still: someone moved it and let go, so it is looked at again and the Bot goes on
    // (waiting for it to come back where it was left never ended); someone moving it now is waited for (native.rs)
    *pointer.at.lock().unwrap_or_else(PoisonError::into_inner) = Some((300, 10));
    assert!(n.act(press((30, 30))).await.is_ok());
    let times = n.take_pressed();
    assert_eq!(times.len(), 3);
}
