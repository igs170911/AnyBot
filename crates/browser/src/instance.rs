//! One running browser: its DevTools connection, its tabs, and its shutdown.

use std::path::Path;
use std::time::Duration;

use serde_json::{Value, json};
use tokio::process::Child;

use crate::cdp::Cdp;
use crate::error::{Error, Result};
use crate::launch::launch;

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
        Ok(Self {
            cdp,
            child: launched.child,
        })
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

    /// Open a blank tab and attach to it.
    pub async fn open_tab(&self) -> Result<Tab> {
        let made = self
            .cdp
            .call("Target.createTarget", json!({ "url": "about:blank" }), None)
            .await?;
        let target_id = text(&made, "targetId")?.to_owned();
        let attached = self
            .cdp
            .call(
                "Target.attachToTarget",
                json!({ "targetId": target_id, "flatten": true }),
                None,
            )
            .await?;
        let session = text(&attached, "sessionId")?.to_owned();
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
