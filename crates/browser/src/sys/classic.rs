//! Safari over `safaridriver`: WebDriver classic, JSON over HTTP on this machine.

use std::path::Path;
use std::time::Duration;

use base64::Engine;
use serde_json::{Value, json};
use tokio::process::Child;

use super::{START_WAIT, end, free_port, spawn};
use crate::error::{Error, Result};

/// A `safaridriver` and its one session.
pub(crate) struct Classic {
    http: reqwest::Client,
    /// `http://127.0.0.1:port/session/<id>`
    base: String,
    child: Option<Child>,
}

fn client() -> Result<reqwest::Client> {
    reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(60))
        .build()
        .map_err(|e| Error::Launch(e.to_string()))
}

/// Whether a WebDriver error says the person has not allowed remote automation in Safari.
pub(crate) fn is_automation_off(message: &str) -> bool {
    let m = message.to_lowercase();
    m.contains("remote automation")
        || m.contains("not enabled")
        || m.contains("safaridriver --enable")
}

fn parsed(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or(Value::Null)
}

impl Classic {
    /// Start `safaridriver` on a free port and open a session.
    pub(crate) async fn start(exe: &Path) -> Result<Self> {
        let port = free_port().await?;
        let child = spawn(exe, &["-p".to_owned(), port.to_string()])?;
        Self::open(&format!("http://127.0.0.1:{port}"), Some(child)).await
    }

    /// Wait for the driver at `root`, then open a session; refused with
    /// [`Error::SafariOff`] while Safari does not allow remote automation.
    pub(crate) async fn open(root: &str, child: Option<Child>) -> Result<Self> {
        let http = client()?;
        let deadline = tokio::time::Instant::now() + START_WAIT;
        while http.get(format!("{root}/status")).send().await.is_err() {
            if tokio::time::Instant::now() >= deadline {
                return Err(Error::Launch("safaridriver did not answer".into()));
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        let caps = json!({ "capabilities": { "alwaysMatch": { "browserName": "safari" } } });
        let made = http
            .post(format!("{root}/session"))
            .header("content-type", "application/json")
            .body(caps.to_string())
            .send()
            .await
            .map_err(|e| Error::Launch(e.to_string()))?;
        let ok = made.status().is_success();
        let body = parsed(&made.text().await.unwrap_or_default());
        if !ok {
            let why = body
                .pointer("/value/message")
                .and_then(Value::as_str)
                .unwrap_or("session refused");
            return Err(if is_automation_off(why) {
                Error::SafariOff
            } else {
                Error::Launch(why.to_owned())
            });
        }
        let id = body
            .pointer("/value/sessionId")
            .and_then(Value::as_str)
            .ok_or_else(|| Error::Launch("no session id".into()))?;
        Ok(Self {
            http,
            base: format!("{root}/session/{id}"),
            child,
        })
    }

    /// One command; the `value` of the answer, or the error it gave.
    async fn call(&self, get: bool, path: &str, body: Value) -> Result<Value> {
        let url = format!("{}/{path}", self.base);
        let req = if get {
            self.http.get(url)
        } else {
            self.http
                .post(url)
                .header("content-type", "application/json")
                .body(body.to_string())
        };
        let res = req.send().await.map_err(|_| Error::Closed)?;
        let ok = res.status().is_success();
        let v = parsed(&res.text().await.map_err(|_| Error::Closed)?);
        let value = v.get("value").cloned().unwrap_or(Value::Null);
        if ok {
            return Ok(value);
        }
        let why = value
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("webdriver error");
        Err(Error::Other(why.to_owned()))
    }

    pub(crate) async fn navigate(&self, url: &str) -> Result<()> {
        self.call(false, "url", json!({ "url": url })).await?;
        Ok(())
    }

    pub(crate) async fn eval(&self, expr: &str) -> Result<String> {
        let script = format!("return ({expr});");
        let v = self
            .call(
                false,
                "execute/sync",
                json!({ "script": script, "args": [] }),
            )
            .await?;
        v.as_str()
            .map(str::to_owned)
            .ok_or_else(|| Error::Cdp("the script gave no text".into()))
    }

    pub(crate) async fn screenshot(&self) -> Result<Vec<u8>> {
        let v = self.call(true, "screenshot", Value::Null).await?;
        let data = v.as_str().unwrap_or_default();
        base64::engine::general_purpose::STANDARD
            .decode(data)
            .map_err(|e| Error::Cdp(e.to_string()))
    }

    pub(crate) async fn back(&self) -> Result<()> {
        self.call(false, "back", json!({})).await?;
        Ok(())
    }

    pub(crate) async fn shutdown(self) {
        let _ = self.http.delete(&self.base).send().await;
        if let Some(mut child) = self.child {
            let _ = child.start_kill();
            end(child).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safari_saying_remote_automation_is_off_is_told_from_other_failures() {
        assert!(is_automation_off(
            "You must enable the 'Allow remote automation' option in Safari's Develop menu"
        ));
        assert!(is_automation_off("Could not create a session: not enabled"));
        assert!(!is_automation_off("Unable to connect"));
    }

    #[test]
    fn an_answer_that_is_not_json_is_nothing() {
        assert_eq!(parsed("nope"), Value::Null);
        assert_eq!(parsed("{\"value\":1}")["value"], 1);
    }
}
