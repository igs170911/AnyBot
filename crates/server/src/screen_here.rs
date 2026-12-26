//! The screen tool on this computer: the backend that gets its driver ready,
//! what it says about itself to the machines page and to the host a hand
//! belongs to (FR-scr-21, FR-scr-24).

use std::path::Path;
use std::sync::Arc;

use anybot_machine::{Caps, LiveScreen, Rechecker, ScreenState};
use anybot_screen::{Backend, NotReady, Person, Prepared, Provision, Status};
use anybot_tools::BoxFuture;
use anybot_tools::needs::State;
use serde_json::Value;

use crate::hand::{caps_here, has_screen};

/// The file that turns the fake screen on in a data folder (only in a build with the `fake-screen` feature).
#[cfg(feature = "fake-screen")]
const FAKE_MARK: &str = "fake-screen";

/// The backend of this computer: the driver that ships next to the program, or the one downloaded into `<data folder>/tools`.
pub(crate) fn backend_in(data_dir: &Path) -> Arc<dyn Backend> {
    // a build for the end-to-end tests gives a folder that has this file a fake screen
    #[cfg(feature = "fake-screen")]
    if data_dir.join(FAKE_MARK).is_file() {
        return Arc::new(anybot_screen::test_support::FakeScreen::demo());
    }
    // a Mac asks for the screen's two switches as soon as AnyBot starts: macOS shows its own window
    #[cfg(not(any(test, feature = "fake-screen")))]
    ask_mac_switches();
    let shipped = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|p| p.join("tools")));
    // the tests of this crate and the end-to-end build never download a driver: they pin none
    #[cfg(any(test, feature = "fake-screen"))]
    let manifest = anybot_screen::Manifest {
        version: "none".to_owned(),
        entries: Vec::new(),
    };
    #[cfg(not(any(test, feature = "fake-screen")))]
    let manifest = anybot_screen::pinned();
    let provision = Provision::new(data_dir.join("tools"), shipped, manifest);
    Arc::new(Prepared::new(
        provision,
        Some(anybot_screen::opener()),
        has_screen,
    ))
}

/// Get the screen tool's driver into the data folder `dir` now, so the screen works from the first start (the
/// installer asks for it); what kept it from coming, in English for the command line.
pub fn fetch_driver(dir: &Path) -> Result<std::path::PathBuf, String> {
    let shipped = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|p| p.join("tools")));
    let provision = Provision::new(dir.join("tools"), shipped, anybot_screen::pinned());
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?
        .block_on(provision.ensure())
        .map_err(|n| match n.params["why"].as_str() {
            Some(why) => format!("{}: {why}", n.code),
            None => n.code,
        })
}

/// `screen` with desktops of their own for the Bots (Linux with Xvfb, the need `own_desktop`): a Bot that finds
/// another conversation on the screen works there instead of waiting. Their files are under `<data folder>/desks`;
/// a watchdog ends them when AnyBot dies. Tests and the end-to-end build have none.
pub(crate) fn with_desks(screen: anybot_screen::Screen, data_dir: &Path) -> anybot_screen::Screen {
    #[cfg(all(target_os = "linux", not(any(test, feature = "fake-screen"))))]
    if has_screen() {
        let shipped = std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(|p| p.join("tools")));
        let provision = Provision::new(data_dir.join("tools"), shipped, anybot_screen::pinned());
        let me = std::env::current_exe().ok();
        if let Some(open) = anybot_screen::xvfb_desk::opener(provision, data_dir.join("desks"), me)
        {
            return screen.with_desks(anybot_screen::Desks::new(open));
        }
    }
    let _ = data_dir;
    screen
}

/// Ask macOS to show its request for each switch the screen needs and this program lacks (only
/// a Mac has any); the app named is the one whose switch the user turns on.
#[cfg(not(any(test, feature = "fake-screen")))]
fn ask_mac_switches() {
    if !has_screen() {
        return;
    }
    let missing = anybot_screen::mac_access::ask_at_start();
    if !missing.is_empty() {
        let names: Vec<&str> = missing.iter().map(|a| a.key()).collect();
        let app = anybot_screen::mac_access::app_name().unwrap_or_default();
        eprintln!(
            "asked macOS to show its request for {} (app: {app})",
            names.join(", ")
        );
    }
}

/// What watching the screen's switches does after one look.
#[derive(Debug, PartialEq, Eq)]
enum Watch {
    /// Look again; whether a switch was seen off.
    Again(bool),
    /// The switches were off and are on now: start again.
    Restart,
    /// Nothing to watch.
    Done,
}

fn watch_step(was_off: bool, status: &Status) -> Watch {
    match status {
        Status::Ready if was_off => Watch::Restart,
        Status::Ready => Watch::Done,
        Status::NotReady(n) if n.code == "mac_permission" => Watch::Again(true),
        Status::NotReady(_) => Watch::Again(was_off),
    }
}

/// Warm up the screen driver in the background at startup so the machine is ready without
/// making the user open 管理 › 機器 and click Retry first. A service starts before the person signs in to the
/// desktop, so it waits for one to show up.
pub(crate) async fn warm_up(state: crate::AppState) {
    tokio::select! {
        () = desktop_up(has_screen, std::time::Duration::from_secs(5)) => {}
        () = state.shutting_down() => return,
    }
    let _ = state.screen().backend().status().await;
    let _ = state.hub().changed(anybot_store::HOST_ID);
}

/// A Mac keeps a running program's answer about Screen Recording until it starts again: when the screen's
/// switches are turned on while AnyBot runs, it starts itself again, so the live view and the Bot's presses work
/// without anyone quitting anything.
pub(crate) async fn restart_when_switched_on(state: crate::AppState) {
    if !cfg!(target_os = "macos") {
        return;
    }
    let mut was_off = false;
    loop {
        let status = state.screen().backend().status().await;
        match watch_step(was_off, &status) {
            Watch::Again(off) => was_off = off,
            Watch::Restart => {
                eprintln!("the screen's switches were turned on: starting again to use them");
                state.run().request_restart();
                return;
            }
            Watch::Done => return,
        }
        tokio::select! {
            () = tokio::time::sleep(std::time::Duration::from_secs(3)) => {}
            () = state.shutting_down() => return,
        }
    }
}

/// Resolves once `has` says there is a desktop, looking every `step`.
async fn desktop_up(has: impl Fn() -> bool, step: std::time::Duration) {
    while !has() {
        tokio::time::sleep(step).await;
    }
}

fn state_of(status: Status) -> ScreenState {
    match status {
        Status::Ready => ScreenState {
            ready: true,
            code: String::new(),
            params: serde_json::Value::Null,
        },
        Status::NotReady(NotReady { code, params }) => ScreenState {
            ready: false,
            code,
            params,
        },
    }
}

/// What this computer can do, with what is known about the screen tool without trying to get it ready.
pub(crate) async fn caps_now(engine_ready: bool, screen: &dyn Backend) -> Caps {
    with_state(caps_here(engine_ready), screen.peek().await)
}

/// Try to get the screen tool ready, then say what this computer can do.
pub(crate) async fn caps_after_retry(engine_ready: bool, screen: &dyn Backend) -> Caps {
    with_state(caps_here(engine_ready), screen.recheck().await)
}

/// `caps` with the state of the screen tool; a screen tool that is ready means there is a screen to use.
fn with_state(mut caps: Caps, status: Status) -> Caps {
    caps.screen = caps.screen || status == Status::Ready;
    // the driver on the list of what AnyBot needs is as the screen tool finds it (FR-set-34)
    if let Some(needs) = caps.needs.as_mut() {
        let ready = status == Status::Ready;
        needs.set(
            "screen_driver",
            if ready { State::Ok } else { State::Missing },
        );
    }
    let state = caps.screen.then_some(status).map(state_of);
    caps.with_screen_state(state)
}

/// The screen of a hand as the host's live view sees it: its video is sent when the host asks, and it is given the person's input.
pub(crate) struct HandScreen {
    pub screen: Arc<dyn Backend>,
    pub encoders: Arc<crate::video::Encoders>,
    /// The person at the host: one at a time has the screen in their hands.
    pub person: Person,
}

impl LiveScreen for HandScreen {
    fn video(&self, out: tokio::sync::mpsc::Sender<Vec<u8>>) -> BoxFuture<'_, ()> {
        let video = crate::video::HandVideo::new(self.screen.clone(), self.encoders.clone());
        Box::pin(async move { video.send(out).await })
    }

    fn input(&self, input: Value) -> BoxFuture<'_, Result<(), String>> {
        Box::pin(async move {
            let done = self.person.input(&self.screen, &input).await;
            done.map_err(|e| e.to_string())
        })
    }
}

/// What a hand does when the host asks it to try again.
pub(crate) struct HandRecheck {
    pub engine_ready: bool,
    pub screen: Arc<dyn Backend>,
}

impl Rechecker for HandRecheck {
    fn recheck(&self) -> BoxFuture<'_, Caps> {
        Box::pin(caps_after_retry(self.engine_ready, self.screen.as_ref()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switches_turned_on_while_running_start_it_again_once() {
        let off = Status::NotReady(NotReady::new("mac_permission"));
        let other = Status::NotReady(NotReady::new("downloading"));
        assert_eq!(watch_step(false, &Status::Ready), Watch::Done);
        assert_eq!(watch_step(false, &off), Watch::Again(true));
        assert_eq!(watch_step(true, &other), Watch::Again(true));
        assert_eq!(watch_step(false, &other), Watch::Again(false));
        assert_eq!(watch_step(true, &Status::Ready), Watch::Restart);
    }
    use anybot_screen::test_support::FakeScreen;
    use serde_json::json;

    // a service that started before the person signed in to the desktop gave up on the screen for good
    #[tokio::test]
    async fn a_desktop_that_shows_up_later_is_waited_for() {
        let looks = std::cell::Cell::new(0);
        let has = || {
            looks.set(looks.get() + 1);
            looks.get() == 3
        };
        desktop_up(has, std::time::Duration::from_millis(1)).await;
        assert_eq!(looks.get(), 3);
    }

    // FR-scr-24
    #[tokio::test]
    async fn the_mac_permission_reason_reaches_the_machines_page_as_its_code() {
        let fake = FakeScreen::demo();
        fake.set_status(Status::NotReady(NotReady::with(
            "mac_permission",
            json!({"missing": ["accessibility"]}),
        )));
        // as on a computer with a desktop, whether or not the one running this has one
        let mut caps = caps_here(true);
        caps.screen = true;
        let state = with_state(caps, fake.recheck().await).screen_state.unwrap();
        assert!(!state.ready);
        assert_eq!(state.code, "mac_permission");
    }

    // FR-scr-24
    #[tokio::test]
    async fn a_machine_with_a_desktop_reports_the_state_of_its_screen_tool_and_one_without_does_not()
     {
        let fake = FakeScreen::demo();
        fake.set_status(Status::NotReady(NotReady::new("no_driver")));
        let c = caps_now(true, &fake).await;
        if c.screen {
            assert_eq!(c.screen_state.map(|s| s.code), Some("no_driver".to_owned()));
        } else {
            assert_eq!(c.screen_state, None);
        }
        fake.set_status(Status::Ready);
        // a screen tool that works is a screen, whatever the desktop sockets say
        let c = caps_after_retry(true, &fake).await;
        assert!(c.screen);
        assert!(c.screen_state.is_some_and(|s| s.ready));
    }
}

#[cfg(all(test, feature = "fake-screen"))]
mod fake_tests {
    use super::*;

    #[test]
    fn a_folder_with_the_mark_gets_the_fake_screen_and_one_without_does_not() {
        let dir = anybot_store::scratch::path("server-tests", "fake-mark");
        std::fs::create_dir_all(&dir).unwrap();
        let rt = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let status = |d: &Path| rt.block_on(backend_in(d).peek());
        assert_ne!(status(&dir), Status::Ready);
        std::fs::write(dir.join(FAKE_MARK), "").unwrap();
        assert_eq!(status(&dir), Status::Ready);
    }
}
