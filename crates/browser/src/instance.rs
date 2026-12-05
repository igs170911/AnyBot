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
    child: Child,
    display: Display,
}

fn text<'a>(v: &'a Value, key: &str) -> Result<&'a str> {
    v.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| Error::Cdp(format!("no {key} in the answer")))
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
        Ok(Self {
            cdp,
            child: launched.child,
            display: launched.display,
        })
    }

    /// Where its windows are: on its own screen, or none (headless, and why).
    pub fn display(&self) -> Display {
        self.display
    }

    /// The process group the browser and its helper processes run in.
    pub fn pgid(&self) -> Option<i32> {
        self.child.id().and_then(|p| i32::try_from(p).ok())
    }

    /// The connection, for commands and events.
    pub fn cdp(&self) -> &Cdp {
        &self.cdp
    }

    /// Whether the browser is still running.
    pub fn alive(&mut self) -> bool {
        !self.cdp.is_closed() && matches!(self.child.try_wait(), Ok(None))
    }

    /// Open a blank tab; the browser attaches to it (held at its start) and says which session.
    pub async fn open_tab(&self) -> Result<Tab> {
        let mut events = self.cdp.subscribe();
        let made = self
            .cdp
            // a window of its own: a tab behind another one is hidden, and its pictures stop
            .call(
                "Target.createTarget",
                json!({ "url": "about:blank", "newWindow": true }),
                None,
            )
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

    /// Close a tab; closing one that is already gone is not an error.
    pub async fn close_tab(&self, target_id: &str) {
        let _ = self
            .cdp
            .call("Target.closeTarget", json!({ "targetId": target_id }), None)
            .await;
    }

    /// Quit the browser (its profile folder stays), and kill it if it will not.
    pub async fn shutdown(mut self) {
        let _ = self.cdp.call("Browser.close", json!({}), None).await;
        if tokio::time::timeout(QUIT_WAIT, self.child.wait())
            .await
            .is_err()
        {
            let _ = self.child.kill().await;
        }
    }
}
