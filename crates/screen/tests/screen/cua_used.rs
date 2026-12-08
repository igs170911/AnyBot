//! Proof that the Bot's looking goes through cua-driver and its pressing does not (#514): the `computer` tool over a
//! fake `cua-driver mcp` and a fake input, with the driver's own log of the tools it was asked for.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use anybot_screen::{App, Button, Cua, Input, Native, Result, Screen};
use anybot_tools::test_support::{AcceptAll, AllowAll, setup};
use anybot_tools::{PermitCheck, Tool};
use serde_json::json;

#[derive(Default)]
struct Presser {
    calls: Mutex<Vec<String>>,
}

impl Presser {
    fn note(&self, s: String) -> Result<()> {
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(s);
        Ok(())
    }
}

impl Input for Presser {
    fn name(&self) -> &'static str {
        "wlr"
    }
    fn set_screen(&self, _w: i32, _h: i32) {}
    fn click(&self, at: (i32, i32), b: Button, count: u8, _mods: u32) -> Result<()> {
        self.note(format!("click {at:?} {b:?} x{count}"))
    }
    fn type_text(&self, text: &str) -> Result<()> {
        self.note(format!("type {text}"))
    }
    fn key(&self, _mods: u32, keysym: u32) -> Result<()> {
        self.note(format!("key {keysym:#x}"))
    }
    fn scroll(&self, at: (i32, i32), lines: i32) -> Result<()> {
        self.note(format!("scroll {at:?} {lines}"))
    }
    fn pointer(&self, at: (i32, i32), _p: Option<(Button, bool)>, _m: u32) -> Result<()> {
        self.note(format!("pointer {at:?}"))
    }
    fn drag(&self, from: (i32, i32), to: (i32, i32)) -> Result<()> {
        self.note(format!("drag {from:?} {to:?}"))
    }
    fn cursor(&self) -> Option<(i32, i32)> {
        None
    }
    fn front(&self) -> Option<App> {
        None
    }
}

fn folder(name: &str) -> PathBuf {
    let d = anybot_store::scratch::path("screen-tests", &format!("cua-used-{name}"));
    assert!(std::fs::create_dir_all(&d).is_ok());
    d
}

fn driver_log(d: &Path) -> Vec<String> {
    std::fs::read_to_string(d.join("cua-driver.log"))
        .unwrap_or_default()
        .lines()
        .map(|l| l.split(' ').next().unwrap_or("").to_owned())
        // the plain `telemetry disable` run is not an mcp call (#A)
        .filter(|t| t != "telemetry")
        .collect()
}

// FR-scr-1
#[tokio::test]
async fn looking_asks_cua_driver_and_pressing_goes_to_our_own_input_not_to_the_driver() {
    let d = folder("see-and-press");
    let exe = d.join("cua-driver");
    assert!(std::fs::hard_link(env!("CARGO_BIN_EXE_fake_cua_driver"), &exe).is_ok());
    let presser = Arc::new(Presser::default());
    let native = Arc::new(Native::new(
        Cua::new(exe),
        Some(presser.clone()),
        d.join("shots"),
    ));
    let screen = Screen::new(native.clone(), Arc::new(AllowAll));
    let check: Arc<dyn PermitCheck> = Arc::new(AcceptAll);
    let tool: Arc<dyn Tool> = screen.tools(&check).remove(0);
    let s = setup("cua-used", 0).await;

    let (ctx, _stop) = s.ctx("c1");
    let seen = tool.run(json!({"action": "screenshot"}), ctx).await;
    assert!(!seen.is_error, "{}", seen.text);
    assert!(
        seen.text.contains("File"),
        "the elements come from the driver: {}",
        seen.text
    );
    let looked = driver_log(&d);
    for want in ["get_desktop_state", "list_windows", "get_window_state"] {
        assert!(looked.iter().any(|t| t == want), "{want} in {looked:?}");
    }
    assert!(
        presser
            .calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_empty()
    );

    let (ctx, _stop) = s.ctx("c2");
    let id = seen
        .text
        .lines()
        .find(|l| l.contains("「File」"))
        .and_then(|l| {
            l.trim_start_matches('[')
                .split(']')
                .next()
                .map(str::to_owned)
        });
    let clicked = tool
        .run(
            json!({"action": "click", "id": id.unwrap_or_default().parse::<i64>().unwrap_or(1)}),
            ctx,
        )
        .await;
    assert!(!clicked.is_error, "{}", clicked.text);
    assert_eq!(native.presser(), "wlr");
    let pressed = presser
        .calls
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    assert!(
        pressed.iter().any(|c| c.starts_with("click")),
        "{pressed:?}"
    );
    let after = driver_log(&d);
    for tool in &after {
        assert!(
            ["get_desktop_state", "list_windows", "get_window_state"].contains(&tool.as_str()),
            "the driver was only asked to look, not to press: {after:?}"
        );
    }
    assert_eq!(native.driver().take_calls().len(), after.len());
}
