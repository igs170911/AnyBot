//! The screen of a computer over a driver (a fake `cua-driver mcp`) and our own input (a fake one).
//! native.rs, native_act.rs and cua.rs are tested here.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use anybot_screen::{
    Act, App, Backend, Button, Cua, Element, Error, Input, Native, Rect, Result, Status,
};

pub(crate) fn dir(name: &str) -> PathBuf {
    let d = anybot_store::scratch::path("screen-tests", &format!("native-{name}"));
    assert!(std::fs::create_dir_all(&d).is_ok());
    d
}

/// A link to the fake driver in its own folder, so its log is this test's alone.
pub(crate) fn driver(d: &Path) -> PathBuf {
    let exe = d.join("cua-driver");
    assert!(std::fs::hard_link(env!("CARGO_BIN_EXE_fake_cua_driver"), &exe).is_ok());
    exe
}

pub(crate) fn log(d: &Path) -> String {
    std::fs::read_to_string(d.join("cua-driver.log")).unwrap_or_default()
}

#[derive(Default)]
pub(crate) struct FakeInput {
    pub(crate) calls: Mutex<Vec<String>>,
    pub(crate) cursor: Mutex<Vec<(i32, i32)>>,
    pub(crate) front: Option<App>,
    pub(crate) front_pid: Option<u32>,
    /// The shadow margins a Chromium window reports (left, top).
    pub(crate) extents: Option<(i32, i32)>,
    /// Clicks fail: the field cannot be reached.
    pub(crate) no_click: bool,
    /// The window this desktop closes when asked.
    pub(crate) closes: Option<i64>,
    /// A keyboard with keys for ASCII only, that comes with this clipboard.
    pub(crate) board: Option<crate::native_paste::Board>,
}

impl FakeInput {
    pub(crate) fn note(&self, s: String) -> Result<()> {
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(s);
        Ok(())
    }
    /// Note what the program has pasted since.
    fn pasted(&self) {
        let _ = (self.board.iter().filter_map(|b| b.pasted())).try_for_each(|t| self.note(t));
    }
    pub(crate) fn calls(&self) -> Vec<String> {
        self.pasted();
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl Input for FakeInput {
    fn name(&self) -> &'static str {
        "fake"
    }
    fn set_screen(&self, w: i32, h: i32) {
        let _ = self.note(format!("screen {w}x{h}"));
    }
    fn click(&self, at: (i32, i32), b: Button, count: u8, mods: u32) -> Result<()> {
        if self.no_click {
            return Err(Error::Failed("no click".into()));
        }
        self.note(format!("click {at:?} {b:?} x{count} mods={mods}"))
    }
    fn type_text(&self, text: &str) -> Result<()> {
        self.note(format!("type {text}"))
    }
    fn has_keys_for(&self, text: &str) -> bool {
        self.board.is_none() || text.is_ascii()
    }
    fn clipboard(&self) -> Option<&dyn anybot_screen::Clipboard> {
        self.board.as_ref().map(|b| b as _)
    }
    fn key(&self, mods: u32, keysym: u32) -> Result<()> {
        self.pasted();
        if let Some(b) = self.board.as_ref().filter(|_| keysym == 0x76) {
            return b.paste(mods);
        }
        self.note(format!("key {mods} {keysym:#x}"))
    }
    fn scroll(&self, at: (i32, i32), lines: i32) -> Result<()> {
        self.note(format!("scroll {at:?} {lines}"))
    }
    fn pointer(&self, at: (i32, i32), press: Option<(Button, bool)>, mods: u32) -> Result<()> {
        self.note(format!("pointer {at:?} {press:?} mods={mods}"))
    }
    fn drag(&self, from: (i32, i32), to: (i32, i32)) -> Result<()> {
        self.note(format!("drag {from:?} {to:?}"))
    }
    fn cursor(&self) -> Option<(i32, i32)> {
        let mut c = self.cursor.lock().unwrap_or_else(PoisonError::into_inner);
        match c.len() {
            0 => None,
            1 => c.first().copied(),
            _ => Some(c.remove(0)),
        }
    }
    fn front_pid(&self) -> Option<u32> {
        self.front_pid
    }
    fn close_window(&self, id: i64) -> bool {
        self.closes == Some(id)
    }
    fn gtk_frame_extents(&self, _window_id: i64) -> Option<(i32, i32)> {
        self.extents
    }
    fn front(&self) -> Option<App> {
        self.front.clone()
    }
}

pub(crate) fn writer() -> App {
    App {
        program: "libreoffice-writer".into(),
        title: "Untitled 1 — LibreOffice Writer".into(),
    }
}

pub(crate) fn native(d: &Path, input: Option<Arc<FakeInput>>) -> Native {
    let input = input.map(|i| i as Arc<dyn Input>);
    Native::new(Cua::new(driver(d)), input, d.join("shots"))
}

pub(crate) fn field() -> Element {
    Element {
        rect: Rect {
            x: 100,
            y: 200,
            w: 40,
            h: 20,
        },
        ..Element::default()
    }
}

// FR-scr-5
#[tokio::test]
async fn a_shot_is_the_desktop_picture_with_the_elements_of_the_window_in_front() {
    let d = dir("shot");
    let input = Arc::new(FakeInput {
        front: Some(writer()),
        ..FakeInput::default()
    });
    let n = native(&d, Some(input.clone()));
    let shot = n.shot().await.ok();
    let shot = shot.unwrap_or_else(|| unreachable!("shot"));
    assert_eq!((shot.frame.w, shot.frame.h), (1280, 800));
    assert_eq!(shot.front.program, "libreoffice-writer");
    let names: Vec<&str> = shot.elements.iter().map(|e| e.name.as_str()).collect();
    assert!(
        names.contains(&"File") && names.contains(&"Edit"),
        "{names:?}"
    );
    let file = shot.elements.iter().find(|e| e.name == "File");
    assert_eq!(
        file.map(|e| e.rect),
        Some(Rect {
            x: 12,
            y: 34,
            w: 36,
            h: 24
        })
    );
    assert_eq!(file.map(|e| e.role.as_str()), Some("menu"));
    let keys: std::collections::HashSet<_> = shot.elements.iter().map(|e| &e.key).collect();
    assert_eq!(keys.len(), shot.elements.len());
    assert!(input.calls().contains(&"screen 1280x800".to_owned()));
    // the scratch screenshot is not left behind
    assert!(!d.join("shots/desktop.png").exists());
}

#[tokio::test]
async fn without_a_way_to_say_which_window_is_in_front_the_drivers_list_is_asked() {
    let d = dir("front");
    let app = native(&d, None).front().await.ok();
    assert_eq!(
        app.map(|a| a.program),
        Some("libreoffice-writer".to_owned())
    );
}

#[tokio::test]
async fn a_working_driver_is_ready_and_a_missing_one_is_a_reason() {
    let d = dir("status");
    assert_eq!(native(&d, None).status().await, Status::Ready);
    let dead = Native::new(Cua::new(d.join("missing")), None, d.join("shots"));
    let s = dead.status().await;
    assert!(matches!(s, Status::NotReady(n) if n.code == "driver_failed"));
}

// FR-scr-24
#[tokio::test]
async fn missing_system_permissions_are_a_reason_the_user_can_act_on() {
    let d = dir("permissions");
    let n = native(&d, None).checking_permissions(true);
    assert_eq!(n.status().await, Status::Ready);
    // without the check the driver is not asked at all
    std::fs::write(d.join("permissions-missing"), "").unwrap();
    let plain = Native::new(Cua::new(d.join("cua-driver")), None, d.join("shots"));
    assert_eq!(plain.status().await, Status::Ready);
    let s = n.status().await;
    let Status::NotReady(why) = s else {
        panic!("ready without the screen recording permission");
    };
    assert_eq!(why.code, "mac_permission");
    assert_eq!(
        why.params["missing"],
        serde_json::json!(["screen_recording"])
    );
    assert!(log(&d).contains("check_permissions {\"prompt\":false}"));
}

// FR-scr-18
#[tokio::test]
async fn our_own_input_does_the_clicks_typing_and_keys() {
    let d = dir("own");
    let input = Arc::new(FakeInput::default());
    let n = native(&d, Some(input.clone()));
    let click = Act::Click {
        at: (5, 6),
        element: None,
        right: true,
        double: false,
        mods: vec!["ctrl".into()],
    };
    assert!(n.act(click).await.is_ok());
    let typed = Act::Type {
        text: "hi".into(),
        into: Some(field()),
        replace: true,
    };
    assert!(n.act(typed).await.is_ok());
    assert!(
        n.act(Act::Key {
            combo: "ctrl+s".into()
        })
        .await
        .is_ok()
    );
    assert!(
        n.act(Act::Scroll {
            at: (1, 2),
            lines: -3
        })
        .await
        .is_ok()
    );
    assert!(
        n.act(Act::Drag {
            from: (1, 2),
            to: (3, 4)
        })
        .await
        .is_ok()
    );
    // select all before replacing: cmd+a on a Mac, ctrl+a elsewhere
    let all = if cfg!(target_os = "macos") {
        "key 64 0x61"
    } else {
        "key 4 0x61"
    };
    assert_eq!(
        input.calls(),
        [
            "click (5, 6) Right x1 mods=4",
            "click (120, 210) Left x1 mods=0",
            all,
            "type hi",
            "key 4 0x73",
            "scroll (1, 2) -3",
            "drag (1, 2) (3, 4)",
        ]
    );
    let bad = n
        .act(Act::Key {
            combo: "ctrl+nokey".into(),
        })
        .await;
    assert!(matches!(bad, Err(Error::Failed(_))));
    // nothing of this went to the driver: it only looks
    assert!(!log(&d).contains("click"));
}

// FR-scr-17
#[tokio::test]
async fn the_bot_waits_while_the_user_moves_the_mouse() {
    let d = dir("user");
    let input = Arc::new(FakeInput::default());
    let n = native(&d, Some(input.clone()));
    // a hand on the mouse keeps it moving
    *input.cursor.lock().unwrap_or_else(PoisonError::into_inner) =
        vec![(10, 10), (80, 40), (150, 70), (220, 100)];
    let r = n.act(Act::Key { combo: "a".into() }).await;
    assert!(matches!(r, Err(Error::NotReady(n)) if n.code == "user_active"));
    assert!(input.calls().is_empty());
    // a pointer that moved once and came to rest (the desktop moving it after a page changed) is not a hand
    *input.cursor.lock().unwrap_or_else(PoisonError::into_inner) =
        vec![(10, 10), (80, 40), (80, 40)];
    assert!(n.act(Act::Key { combo: "a".into() }).await.is_ok());
    input
        .calls
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clear();
    // a pointer that stays where it is (wherever that is) does not stop anything
    *input.cursor.lock().unwrap_or_else(PoisonError::into_inner) = vec![(300, 300)];
    assert!(n.act(Act::Key { combo: "a".into() }).await.is_ok());
    assert_eq!(input.calls().len(), 1);
}

// FR-scr-15, FR-scr-17
#[tokio::test]
async fn the_persons_own_hand_is_not_waited_for_and_presses_and_moves_reach_the_pointer() {
    let d = dir("person");
    let input = Arc::new(FakeInput::default());
    let n = native(&d, Some(input.clone()));
    // the pointer is moving (it is the person's), and still the person's actions go through
    *input.cursor.lock().unwrap_or_else(PoisonError::into_inner) =
        vec![(10, 10), (80, 40), (150, 70), (220, 100)];
    let press = |down| Act::Press {
        at: (5, 6),
        button: Button::Right,
        down,
        mods: vec!["ctrl".into()],
    };
    assert!(n.act_by_person(Act::Move { at: (1, 2) }).await.is_ok());
    assert!(n.act_by_person(press(true)).await.is_ok());
    assert!(n.act_by_person(press(false)).await.is_ok());
    assert_eq!(
        input.calls(),
        [
            "pointer (1, 2) None mods=0",
            "pointer (5, 6) Some((Right, true)) mods=4",
            "pointer (5, 6) Some((Right, false)) mods=4",
        ]
    );
    // the Bot's own act still waits
    let r = n.act(Act::Move { at: (1, 2) }).await;
    assert!(matches!(r, Err(Error::NotReady(n)) if n.code == "user_active"));
    // the person let go of the mouse somewhere else than the live view left it: still is still, the Bot goes on
    // (it waited forever for the pointer to come back to where the live view left it)
    *input.cursor.lock().unwrap_or_else(PoisonError::into_inner) = vec![(300, 300)];
    assert!(n.act(Act::Move { at: (1, 2) }).await.is_ok());
    assert!(n.act(Act::Move { at: (7, 8) }).await.is_ok());
}

#[tokio::test]
async fn where_the_driver_does_it_a_press_and_release_is_one_click_and_a_move_is_nothing() {
    let d = dir("person-driver");
    let n = native(&d, None);
    assert!(n.act_by_person(Act::Move { at: (1, 2) }).await.is_ok());
    let press = |down| Act::Press {
        at: (7, 8),
        button: Button::Left,
        down,
        mods: vec![],
    };
    assert!(n.act_by_person(press(true)).await.is_ok());
    assert!(log(&d).is_empty() || !log(&d).contains("click"));
    assert!(n.act_by_person(press(false)).await.is_ok());
    assert!(log(&d).contains("click"), "{}", log(&d));
}

#[tokio::test]
async fn where_the_driver_presses_things_the_actions_go_to_it_in_screen_pixels() {
    let d = dir("driver");
    let n = native(&d, None);
    let click = Act::Click {
        at: (7, 8),
        element: None,
        right: false,
        double: true,
        mods: vec![],
    };
    assert!(n.act(click).await.is_ok());
    assert!(
        n.act(Act::Key {
            combo: "ctrl+shift+Tab".into()
        })
        .await
        .is_ok()
    );
    assert!(
        n.act(Act::Scroll {
            at: (1, 2),
            lines: 4
        })
        .await
        .is_ok()
    );
    assert!(
        n.act(Act::OpenApp {
            name: "calculator".into(),
            file: None,
            new_window: false,
            profile: None,
        })
        .await
        .is_ok()
    );
    let with_file = Act::OpenApp {
        name: "writer".into(),
        file: Some("/home/u/a.docx".into()),
        new_window: false,
        profile: None,
    };
    assert!(n.act(with_file).await.is_ok());
    let l = log(&d);
    assert!(
        l.contains(r#""scope":"desktop""#) && l.contains(r#""count":2"#),
        "{l}"
    );
    assert!(
        l.contains(r#""modifiers":["ctrl","shift"]"#) && l.contains(r#""key":"Tab""#),
        "{l}"
    );
    assert!(
        l.contains(r#""direction":"down""#) && l.contains(r#""amount":4"#),
        "{l}"
    );
    assert!(l.contains(r#"launch_app {"name":"calculator"}"#), "{l}");
    assert!(
        l.contains(r#""additional_arguments":["/home/u/a.docx"]"#),
        "{l}"
    );
    // a refusal says so, by either of the ways the driver says it
    let typed = Act::Type {
        text: "refuse".into(),
        into: None,
        replace: false,
    };
    assert!(matches!(n.act(typed).await, Err(Error::Failed(_))));
    let boom = n
        .act(Act::Key {
            combo: "Boom".into(),
        })
        .await;
    assert!(matches!(boom, Err(Error::Failed(w)) if w.contains("Background delivery")));
}

#[tokio::test]
async fn a_driver_can_be_checked_again_and_still_looks() {
    let d = dir("restart");
    let n = native(&d, None);
    assert_eq!(n.status().await, Status::Ready);
    assert_eq!(n.recheck().await, Status::Ready);
    assert!(n.shot().await.is_ok());
}

// FR-scr-14
#[tokio::test]
async fn the_live_picture_is_only_the_desktop_without_reading_elements() {
    let d = dir("live");
    let n = native(&d, None);
    let f = n.live().await.ok();
    assert_eq!(f.map(|f| (f.w, f.h)), Some((1280, 800)));
    assert!(!log(&d).contains("get_window_state"));
}

// FR-scr-10
#[tokio::test]
async fn the_window_of_anybot_or_of_what_runs_it_is_never_pressed_into() {
    let d = dir("own");
    // the window in front is this very program (as AnyBot's own terminal would be one of its parents)
    let input = Arc::new(FakeInput {
        front_pid: Some(std::process::id()),
        ..FakeInput::default()
    });
    let n = native(&d, Some(input.clone()));
    let key = Act::Key {
        combo: "ctrl+c".into(),
    };
    assert_eq!(
        n.act(key.clone()).await,
        Err(Error::NotReady(anybot_screen::NotReady::new("own_window")))
    );
    assert!(input.calls().is_empty());
    // another program's window gets it
    let other = Arc::new(FakeInput {
        front_pid: Some(u32::MAX),
        ..FakeInput::default()
    });
    let n = native(&dir("own-other"), Some(other.clone()));
    assert!(n.act(key).await.is_ok());
    assert!(!other.calls().is_empty());
}
