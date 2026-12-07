//! macOS: the two switches AnyBot needs to work the screen (Accessibility, Screen Recording),
//! asked for when this computer's AnyBot is chosen (or was chosen before), before it starts: macOS's own request
//! window, System Settings opened at the switch, and the page going on by itself once they are on.

use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::catalog::{Lang, text};
use crate::setup::{esc, frame};

/// `anybot-desktop --access` prints what is given and exits (asked in a new process: macOS keeps
/// a running program's answer about screen recording until it restarts).
pub const FLAG: &str = "--access";

/// One of the switches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Switch {
    /// Seeing other apps' buttons and pressing them, typing.
    Accessibility,
    /// Seeing the screen.
    Screen,
}

const BOTH: [Switch; 2] = [Switch::Accessibility, Switch::Screen];

impl Switch {
    /// The name in `?which=` and in the state JSON.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Accessibility => "accessibility",
            Self::Screen => "screen",
        }
    }

    /// System Settings at this switch's list.
    pub const fn page(self) -> &'static str {
        match self {
            Self::Accessibility => {
                "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"
            }
            Self::Screen => {
                "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture"
            }
        }
    }

    /// Its name's key in the catalog.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Accessibility => "access.accessibility",
            Self::Screen => "access.screen",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        BOTH.into_iter().find(|s| s.key() == key)
    }
}

/// Which switches are on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Given {
    pub accessibility: bool,
    pub screen: bool,
}

impl Given {
    pub const ALL: Self = Self {
        accessibility: true,
        screen: true,
    };

    pub const fn all(self) -> bool {
        self.accessibility && self.screen
    }

    pub const fn has(self, s: Switch) -> bool {
        match s {
            Switch::Accessibility => self.accessibility,
            Switch::Screen => self.screen,
        }
    }

    /// The first switch that is off.
    pub fn first_missing(self) -> Option<Switch> {
        BOTH.into_iter().find(|s| !self.has(*s))
    }

    /// As JSON, for the page and for `--access`.
    pub fn json(self) -> String {
        format!(
            "{{\"accessibility\":{},\"screen\":{}}}",
            self.accessibility, self.screen
        )
    }

    /// Read [`Given::json`] back.
    pub fn parse(s: &str) -> Option<Self> {
        let v: serde_json::Value = serde_json::from_str(s.trim()).ok()?;
        Some(Self {
            accessibility: v.get("accessibility")?.as_bool()?,
            screen: v.get("screen")?.as_bool()?,
        })
    }
}

/// What macOS says for this process.
#[cfg(target_os = "macos")]
pub fn here() -> Given {
    Given {
        accessibility: macos_accessibility_client::accessibility::application_is_trusted(),
        screen: core_graphics::access::ScreenCaptureAccess.preflight(),
    }
}

/// Only a Mac has these switches.
#[cfg(not(target_os = "macos"))]
pub const fn here() -> Given {
    Given::ALL
}

/// What is given now, asked in a new process of this program (macOS counts it to this app).
pub fn fresh() -> Given {
    if !cfg!(target_os = "macos") {
        return Given::ALL;
    }
    std::env::current_exe()
        .ok()
        .and_then(|exe| Command::new(exe).arg(FLAG).output().ok())
        .and_then(|out| Given::parse(&String::from_utf8_lossy(&out.stdout)))
        .unwrap_or_else(here)
}

/// 「先跳過」 for this run.
static SKIPPED: AtomicBool = AtomicBool::new(false);
/// macOS's request was shown once this run (the page reloading does not show it again).
static ASKED: AtomicBool = AtomicBool::new(false);

pub fn skip() {
    SKIPPED.store(true, Ordering::Relaxed);
}

/// The page comes before the AnyBot: a Mac with a switch off, not skipped.
pub fn needed() -> Option<Given> {
    if !cfg!(target_os = "macos") || SKIPPED.load(Ordering::Relaxed) {
        return None;
    }
    let given = fresh();
    (!given.all()).then_some(given)
}

/// Ask macOS for its request window for `s` (it also puts AnyBot in the list).
#[cfg(target_os = "macos")]
fn request(s: Switch) {
    // the answer is whether it is on now, which the page asks again anyway
    let _ = match s {
        Switch::Accessibility => {
            macos_accessibility_client::accessibility::application_is_trusted_with_prompt()
        }
        Switch::Screen => core_graphics::access::ScreenCaptureAccess.request(),
    };
}

#[cfg(not(target_os = "macos"))]
const fn request(_: Switch) {}

fn open_settings(s: Switch) {
    if let Err(e) = Command::new("/usr/bin/open").arg(s.page()).spawn() {
        eprintln!("anybot-desktop: cannot open System Settings: {e}");
    }
}

/// 「打開設定」 for `which`; with none, the first time this run only: ask macOS for each
/// switch that is off and open the first one's page.
pub fn open(which: Option<Switch>) {
    if !cfg!(target_os = "macos") {
        return;
    }
    if let Some(s) = which {
        request(s);
        open_settings(s);
        return;
    }
    if ASKED.swap(true, Ordering::Relaxed) {
        return;
    }
    let given = fresh();
    for s in BOTH.into_iter().filter(|s| !given.has(*s)) {
        request(s);
    }
    if let Some(s) = given.first_missing() {
        open_settings(s);
    }
}

/// The page: each switch, on or with 「打開設定」; it asks again every second and goes on to
/// the AnyBot by itself when both are on.
pub fn page(lang: Lang, given: Given) -> String {
    let rows: String = BOTH
        .into_iter()
        .map(|s| {
            let name = esc(text(lang, s.label()));
            let state = if given.has(s) {
                format!("<span class=\"on\">{}</span>", esc(text(lang, "access.on")))
            } else {
                format!(
                    "<button type=\"button\" data-open=\"{}\">{}</button>",
                    s.key(),
                    esc(text(lang, "access.open"))
                )
            };
            format!("<div class=\"row\"><span>{name}</span>{state}</div>")
        })
        .collect();
    let body = format!(
        "<h1>{title}</h1><p>{lead}</p><section>{rows}</section><p>{how}</p>\
         <a class=\"button second\" href=\"local?skip=1\">{skip}</a>\
         <script>{SCRIPT}const SHOWN={shown};</script>",
        title = esc(text(lang, "access.title")),
        lead = esc(text(lang, "access.lead")),
        how = esc(text(lang, "access.how")),
        skip = esc(text(lang, "access.skip")),
        shown = given.json(),
    );
    frame(lang, &body)
}

/// Opens the first switch once, wires the buttons, and asks every second.
const SCRIPT: &str = "fetch('access/open').catch(()=>{});\
document.addEventListener('click',e=>{const k=e.target.dataset&&e.target.dataset.open;\
if(k)fetch('access/open?which='+k).catch(()=>{});});\
setInterval(async()=>{try{const g=await (await fetch('access/state')).json();\
if(g.accessibility&&g.screen)location.replace('local');\
else if(JSON.stringify(g)!==JSON.stringify(SHOWN))location.replace('access');}catch(_){}},1000);";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_state_round_trips_and_names_the_first_missing_switch() {
        let g = Given {
            accessibility: true,
            screen: false,
        };
        assert_eq!(Given::parse(&g.json()), Some(g));
        assert_eq!(Given::parse("nonsense"), None);
        assert_eq!(g.first_missing(), Some(Switch::Screen));
        assert!(!g.all());
        assert_eq!(Given::ALL.first_missing(), None);
        assert_eq!(Switch::from_key("screen"), Some(Switch::Screen));
        assert_eq!(Switch::from_key("x"), None);
        assert!(Switch::Screen.page().ends_with("Privacy_ScreenCapture"));
    }

    #[test]
    fn the_page_shows_each_switch_and_goes_on_by_itself() {
        let g = Given {
            accessibility: true,
            screen: false,
        };
        let html = page(Lang::ZhTw, g);
        assert!(html.contains(text(Lang::ZhTw, "access.on")));
        assert!(html.contains("data-open=\"screen\""));
        assert!(!html.contains("data-open=\"accessibility\""));
        assert!(html.contains("href=\"local?skip=1\""));
        assert!(html.contains("location.replace('local')"));
        assert!(html.contains(&g.json()));
    }

    #[test]
    fn off_a_mac_nothing_is_needed() {
        if !cfg!(target_os = "macos") {
            assert_eq!(fresh(), Given::ALL);
            assert_eq!(needed(), None);
        }
    }
}
