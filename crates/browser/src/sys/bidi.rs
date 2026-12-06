//! Firefox over WebDriver BiDi: the same WebSocket client as DevTools (`Cdp`) speaks it, since
//! both are `{id, method, params}` in and `{id, result}` out. No geckodriver is needed.

use std::path::Path;

use base64::Engine;
use serde_json::{Value, json};
use tokio::process::Child;

use super::{START_WAIT, end, free_port, spawn};
use crate::cdp::Cdp;
use crate::error::{Error, Result};

/// A Firefox and its one tab.
pub(crate) struct Bidi {
    cdp: Cdp,
    context: String,
    child: Option<Child>,
}

fn string_of(v: &Value, pointer: &str) -> Result<String> {
    v.pointer(pointer)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| Error::Cdp(format!("no {pointer} in the answer")))
}

impl Bidi {
    /// Start Firefox without a window (`-headless`) on `profile`, and connect to it.
    pub(crate) async fn start(exe: &Path, profile: &Path) -> Result<Self> {
        tokio::fs::create_dir_all(profile)
            .await
            .map_err(|e| Error::Launch(e.to_string()))?;
        let port = free_port().await?;
        let args = [
            format!("--remote-debugging-port={port}"),
            "--profile".to_owned(),
            profile.to_string_lossy().into_owned(),
            "-no-remote".to_owned(),
            "-headless".to_owned(),
            "about:blank".to_owned(),
        ];
        let child = spawn(exe, &args)?;
        Self::connect(&format!("ws://127.0.0.1:{port}/session"), Some(child)).await
    }

    /// Connect to the BiDi endpoint at `url` (it may take a while to listen) and start a session.
    pub(crate) async fn connect(url: &str, child: Option<Child>) -> Result<Self> {
        let deadline = tokio::time::Instant::now() + START_WAIT;
        let cdp = loop {
            match Cdp::connect(url).await {
                Ok(c) => break c,
                Err(e) if tokio::time::Instant::now() >= deadline => {
                    return Err(Error::Launch(e.to_string()));
                }
                Err(_) => tokio::time::sleep(std::time::Duration::from_millis(250)).await,
            }
        };
        cdp.call("session.new", json!({ "capabilities": {} }), None)
            .await?;
        let tree = cdp.call("browsingContext.getTree", json!({}), None).await?;
        let context = string_of(&tree, "/contexts/0/context")?;
        Ok(Self {
            cdp,
            context,
            child,
        })
    }

    pub(crate) async fn navigate(&self, url: &str) -> Result<()> {
        let p = json!({ "context": self.context, "url": url, "wait": "complete" });
        self.cdp.call("browsingContext.navigate", p, None).await?;
        Ok(())
    }

    pub(crate) async fn eval(&self, expr: &str) -> Result<String> {
        let p = json!({
            "expression": expr, "target": { "context": self.context },
            "awaitPromise": false, "resultOwnership": "none",
        });
        let got = self.cdp.call("script.evaluate", p, None).await?;
        if got.get("type").and_then(Value::as_str) == Some("exception") {
            let why = got
                .pointer("/exceptionDetails/text")
                .and_then(Value::as_str)
                .unwrap_or("script error");
            return Err(Error::Other(why.to_owned()));
        }
        string_of(&got, "/result/value")
    }

    pub(crate) async fn screenshot(&self) -> Result<Vec<u8>> {
        let p = json!({ "context": self.context, "origin": "document" });
        let got = self
            .cdp
            .call("browsingContext.captureScreenshot", p, None)
            .await?;
        let data = string_of(&got, "/data")?;
        base64::engine::general_purpose::STANDARD
            .decode(data)
            .map_err(|e| Error::Cdp(e.to_string()))
    }

    pub(crate) async fn back(&self) -> Result<()> {
        let p = json!({ "context": self.context, "delta": -1 });
        self.cdp
            .call("browsingContext.traverseHistory", p, None)
            .await?;
        Ok(())
    }

    pub(crate) async fn shutdown(self) {
        let _ = self.cdp.call("browser.close", json!({}), None).await;
        if let Some(child) = self.child {
            end(child).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_is_read_by_its_place_in_the_answer() {
        let v = json!({ "result": { "value": "x" } });
        assert_eq!(string_of(&v, "/result/value").unwrap(), "x");
        assert!(string_of(&v, "/data").is_err());
    }
}
