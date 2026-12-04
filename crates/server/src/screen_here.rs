//! The screen tool on this computer: the backend that gets its driver ready,
//! what it says about itself to the machines page and to the host a hand
//! belongs to (FR-scr-21, FR-scr-24).

use std::path::Path;
use std::sync::Arc;

use anybot_machine::{Caps, LiveScreen, Rechecker, ScreenState};
use anybot_screen::{Backend, NotReady, Prepared, Provision, Status, pinned};
use anybot_tools::BoxFuture;
use base64::Engine;
use serde_json::{Value, json};

use crate::hand::{caps_here, has_screen};

/// The backend of this computer: the driver that ships next to the program, or the one downloaded into `<data folder>/tools`.
pub(crate) fn backend_in(data_dir: &Path) -> Arc<dyn Backend> {
    let shipped = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|p| p.join("tools")));
    let provision = Provision::new(data_dir.join("tools"), shipped, pinned());
    // no adapter to a driver exists yet (#65 decides which driver): the state says so
    Arc::new(Prepared::new(provision, None, has_screen()))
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
    let caps = caps_here(engine_ready);
    let state = caps.screen.then_some(screen.peek().await).map(state_of);
    caps.with_screen_state(state)
}

/// Try to get the screen tool ready, then say what this computer can do.
pub(crate) async fn caps_after_retry(engine_ready: bool, screen: &dyn Backend) -> Caps {
    let caps = caps_here(engine_ready);
    let state = caps.screen.then_some(screen.recheck().await).map(state_of);
    caps.with_screen_state(state)
}

/// The picture of a screen as the `frame` event the page gets: the PNG, its size, the screen's size.
pub(crate) fn frame_body(picture: &anybot_screen::Picture) -> Value {
    json!({
        "data": base64::engine::general_purpose::STANDARD.encode(&picture.png),
        "mime": "image/png",
        "w": picture.w, "h": picture.h,
        "sw": picture.screen_w, "sh": picture.screen_h,
    })
}

/// The screen of a hand as the host's live view sees it: looked at when the host asks, and given the person's input.
pub(crate) struct HandScreen(pub Arc<dyn Backend>);

impl LiveScreen for HandScreen {
    fn look(&self) -> BoxFuture<'_, Option<(u64, String)>> {
        Box::pin(async move {
            if !matches!(self.0.peek().await, Status::Ready) {
                return None;
            }
            let frame = self.0.live().await.ok()?;
            let picture = anybot_screen::picture(&frame);
            Some((picture.fingerprint, frame_body(&picture).to_string()))
        })
    }

    fn input(&self, input: Value) -> BoxFuture<'_, Result<(), String>> {
        Box::pin(async move {
            let frame = self.0.live().await.map_err(|e| e.to_string())?;
            let act = anybot_screen::input_act(&input, (frame.w, frame.h))
                .ok_or_else(|| "not an input".to_owned())?;
            self.0.act(act).await.map_err(|e| e.to_string())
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
    use anybot_screen::test_support::FakeScreen;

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
        let c = caps_after_retry(true, &fake).await;
        assert_eq!(c.screen_state.is_some(), c.screen);
        assert!(c.screen_state.is_none_or(|s| s.ready));
    }
}
