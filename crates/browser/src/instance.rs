//! One running browser: its DevTools connection, its tabs, and its shutdown.

use std::path::Path;
use std::time::Duration;

use serde_json::{Value, json};
use tokio::process::Child;

use crate::cdp::Cdp;
use crate::error::{Error, Result};
use crate::launch::{Display, launch};

/// How long the browser gets to quit before it is killed.
const QUIT_WAIT: Duration = Duration::from_secs(3);

/// A tab and the DevTools session attached to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tab {
    /// The browser's id of the tab.
    pub target_id: String,
    /// The session commands for this tab are sent with.
    pub session: String,
}

/// A browser process on one profile folder.
#[derive(Debug)]
pub struct Instance {
    cdp: Cdp,
    /// `None`: the person's own browser, which was running already and is never quit from here.
    child: Option<Child>,
    display: Display,
}

fn text<'a>(v: &'a Value, key: &str) -> Result<&'a str> {
    v.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| Error::Cdp(format!("no {key} in the answer")))
}

/// A Mac: each page's window goes off the left edge of the screen as soon as it opens (macOS keeps a strip of it
/// in sight), so the Bot's browser does not cover the person's screen. Not minimized: a minimized page gets no
/// animation frames, and pages that wait for one never go on.
#[cfg(target_os = "macos")]
fn keep_aside(cdp: Cdp) {
    let mut events = cdp.subscribe();
    tokio::spawn(async move {
        // the window it started with
        if let Ok(list) = cdp.call("Target.getTargets", json!({}), None).await {
            let pages = list.get("targetInfos").and_then(Value::as_array);
            for t in pages.into_iter().flatten() {
                if let Some(id) = page_id(t) {
                    aside(&cdp, id).await;
                }
            }
        }
        loop {
            match events.recv().await {
                Ok(ev) if ev.method == "Target.attachedToTarget" => {
                    if let Some(id) = ev.params.get("targetInfo").and_then(page_id) {
                        aside(&cdp, id).await;
                    }
                }
                Ok(_) | Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
                Err(tokio::sync::broadcast::error::RecvError::Closed) => return,
            }
        }
    });
}

/// The id of a target that is a page.
#[cfg(target_os = "macos")]
fn page_id(info: &Value) -> Option<&str> {
    (info.get("type").and_then(Value::as_str) == Some("page"))
        .then(|| info.get("targetId").and_then(Value::as_str))
        .flatten()
}

#[cfg(target_os = "macos")]
async fn aside(cdp: &Cdp, target: &str) {
    move_window(cdp, target, false).await;
}

/// Move the window of page `target` into sight (`shown`), or off the left edge of the screen. Only a Mac's
/// windows are moved: elsewhere they sit on the browser's own screen, which only the live view shows.
#[cfg(target_os = "macos")]
pub(crate) async fn move_window(cdp: &Cdp, target: &str, shown: bool) {
    let Ok(w) = cdp
        .call(
            "Browser.getWindowForTarget",
            json!({ "targetId": target }),
            None,
        )
        .await
    else {
        return;
    };
    if let Some(id) = w.get("windowId").and_then(Value::as_i64) {
        let (left, top) = if shown { (100, 60) } else { (-10_000, 30) };
        let bounds = json!({ "windowId": id, "bounds": { "left": left, "top": top } });
        let _ = cdp.call("Browser.setWindowBounds", bounds, None).await;
    }
}

/// A blank page in a window of its own. A Mac's window is made off the screen's edge and behind (made on the
/// screen and moved after, it showed for a moment on the person's screen each time a page was opened).
fn new_window() -> Value {
    if cfg!(target_os = "macos") {
        json!({ "url": "about:blank", "newWindow": true, "background": true,
            "left": -10_000, "top": 30, "width": 1280, "height": 900 })
    } else {
        json!({ "url": "about:blank", "newWindow": true })
    }
}

impl Instance {
    /// Start `exe` on `user_data_dir` and connect to it.
    pub async fn start(exe: &Path, user_data_dir: &Path) -> Result<Self> {
        let launched = launch(exe, user_data_dir).await?;
        let cdp = Cdp::connect(&launched.ws_url).await?;
        // every new page (the ones made here and popups) is held at its start until its guard is in place
        let auto = json!({
            "autoAttach": true, "waitForDebuggerOnStart": true, "flatten": true,
            "filter": [{ "type": "page" }, { "exclude": true }],
        });
        cdp.call("Target.setAutoAttach", auto, None).await?;
        // so a closed page is told too
        cdp.call(
            "Target.setDiscoverTargets",
            json!({ "discover": true }),
            None,
        )
        .await?;
        #[cfg(target_os = "macos")]
        if launched.display == Display::Own {
            keep_aside(cdp.clone());
        }
        Ok(Self {
            cdp,
            child: Some(launched.child),
            display: launched.display,
        })
    }

    /// Connect to the person's own browser at `ws_url`: it asks them whether to allow this. Its pages are left
    /// alone: no page of theirs is attached to, only the ones opened here ([`Instance::open_tab`]).
    pub async fn join(ws_url: &str) -> Result<Self> {
        let cdp = Cdp::connect(ws_url).await?.of_person();
        // told of pages that come and go, without being attached to them
        let discover =
            json!({ "discover": true, "filter": [{ "type": "page" }, { "exclude": true }] });
        cdp.call("Target.setDiscoverTargets", discover, None)
            .await?;
        Ok(Self {
            cdp,
            child: None,
            display: Display::Own,
        })
    }

    /// Where its windows are: on its own screen, or none (headless, and why).
    pub fn display(&self) -> Display {
        self.display
    }

    /// The process group the browser and its helper processes run in.
    pub fn pgid(&self) -> Option<i32> {
        self.child
            .as_ref()?
            .id()
            .and_then(|p| i32::try_from(p).ok())
    }

    /// The connection, for commands and events.
    pub fn cdp(&self) -> &Cdp {
        &self.cdp
    }

    /// Whether the browser is still running.
    pub fn alive(&mut self) -> bool {
        let runs = |c: &mut Child| matches!(c.try_wait(), Ok(None));
        !self.cdp.is_closed() && self.child.as_mut().is_none_or(runs)
    }

    /// Open a blank tab; the browser attaches to it (held at its start) and says which session.
    pub async fn open_tab(&self) -> Result<Tab> {
        if self.cdp.is_persons() {
            return self.open_in_persons().await;
        }
        let mut events = self.cdp.subscribe();
        let made = self
            .cdp
            // a window of its own: a tab behind another one is hidden, and its pictures stop
            .call("Target.createTarget", new_window(), None)
            .await?;
        let target_id = text(&made, "targetId")?.to_owned();
        let wait = async {
            while let Ok(ev) = events.recv().await {
                if ev.method == "Target.attachedToTarget"
                    && ev
                        .params
                        .pointer("/targetInfo/targetId")
                        .and_then(Value::as_str)
                        == Some(&target_id)
                {
                    return ev
                        .params
                        .get("sessionId")
                        .and_then(Value::as_str)
                        .map(str::to_owned);
                }
            }
            None
        };
        let session = tokio::time::timeout(Duration::from_secs(10), wait)
            .await
            .ok()
            .flatten()
            .ok_or_else(|| Error::Cdp("the new tab was not attached".into()))?;
        Ok(Tab { target_id, session })
    }

    /// A window of the Bot's own in the person's browser, in sight: they see what is done in it.
    async fn open_in_persons(&self) -> Result<Tab> {
        let window =
            json!({ "url": "about:blank", "newWindow": true, "width": 1280, "height": 900 });
        let made = self.cdp.call("Target.createTarget", window, None).await?;
        let target_id = text(&made, "targetId")?.to_owned();
        let to = json!({ "targetId": target_id, "flatten": true });
        let got = self.cdp.call("Target.attachToTarget", to, None).await?;
        let session = text(&got, "sessionId")?.to_owned();
        Ok(Tab { target_id, session })
    }

    /// Close a tab; closing one that is already gone is not an error.
    pub async fn close_tab(&self, target_id: &str) {
        let _ = self
            .cdp
            .call("Target.closeTarget", json!({ "targetId": target_id }), None)
            .await;
    }

    /// Quit the browser (its profile folder stays), and kill it if it will not. The person's own is only let go of.
    pub async fn shutdown(self) {
        let Some(mut child) = self.child else {
            return;
        };
        let _ = self.cdp.call("Browser.close", json!({}), None).await;
        if tokio::time::timeout(QUIT_WAIT, child.wait()).await.is_err() {
            let _ = child.kill().await;
        }
    }
}
