//! What the screen of an MCP App asks of its server, through AnyBot: its page, another resource, and calls of
//! the tools a screen may call (only of this server, only those whose visibility names `app`).

use std::sync::{Arc, PoisonError};
use std::time::Duration;

use anybot_store::Db;
use base64::Engine;
use rmcp::model::ReadResourceRequestParams;
use serde_json::Value;

use super::{Slot, connect_error};
use crate::error::{Error, Result};
use crate::tool::Remote;

/// How long reading a resource may take.
const READ: Duration = Duration::from_secs(30);

/// The page of a screen of an MCP App, as `resources/read` gave it.
#[derive(Debug, Clone, PartialEq)]
pub struct Page {
    /// The HTML document.
    pub html: String,
    /// `_meta.ui.csp` (`null` when the server declared none).
    pub csp: Value,
    /// `_meta.ui.permissions` (`null` when none).
    pub permissions: Value,
    /// `_meta.ui.prefersBorder`.
    pub prefers_border: Option<bool>,
}

/// The page in a `resources/read` answer: the entry for `uri` (else the first), as text or base64.
pub(crate) fn page_of(result: &Value, uri: &str) -> Option<Page> {
    let contents = result.get("contents")?.as_array()?;
    let entry = contents
        .iter()
        .find(|c| c.get("uri").and_then(Value::as_str) == Some(uri))
        .or_else(|| contents.first())?;
    let html = match entry.get("text").and_then(Value::as_str) {
        Some(t) => t.to_owned(),
        None => {
            let blob = entry.get("blob")?.as_str()?;
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(blob)
                .ok()?;
            String::from_utf8(bytes).ok()?
        }
    };
    let ui = &entry["_meta"]["ui"];
    Some(Page {
        html,
        csp: ui
            .get("csp")
            .filter(|c| c.is_object())
            .cloned()
            .unwrap_or(Value::Null),
        permissions: ui
            .get("permissions")
            .filter(|p| p.is_object())
            .cloned()
            .unwrap_or(Value::Null),
        prefers_border: ui.get("prefersBorder").and_then(Value::as_bool),
    })
}

impl Slot {
    /// `resources/read` of `uri` on this server, as JSON.
    pub(crate) async fn read(self: &Arc<Self>, db: &Db, uri: &str) -> Result<Value> {
        let conn = self.ready(db, false).await?;
        let params = ReadResourceRequestParams::new(uri);
        let read = tokio::time::timeout(READ, conn.service.read_resource(params))
            .await
            .map_err(|_| Error::Timeout)?
            .map_err(connect_error)?;
        serde_json::to_value(&read).map_err(connect_error)
    }

    /// The page of a screen, read once and kept while this setup lasts.
    pub(crate) async fn page(self: &Arc<Self>, db: &Db, uri: &str) -> Result<Page> {
        let kept = self
            .pages
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(uri)
            .cloned();
        if let Some(p) = kept {
            return Ok(p);
        }
        let read = self.read(db, uri).await?;
        let page = page_of(&read, uri).ok_or_else(|| Error::NoPage(uri.to_owned()))?;
        self.pages
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(uri.to_owned(), page.clone());
        Ok(page)
    }

    /// The tool the server calls `name`, whoever may call it (connecting first if need be).
    pub(crate) async fn remote(self: &Arc<Self>, db: &Db, name: &str) -> Result<Option<Remote>> {
        self.ready(db, false).await?;
        let remotes = self.remotes.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(remotes.iter().find(|r| r.name == name).cloned())
    }

    /// A screen calls `name`: only a tool of this server a screen may call; one that does not only read needs
    /// the person's yes first (`confirmed`).
    pub(crate) async fn app_call(
        self: &Arc<Self>,
        db: &Db,
        name: &str,
        args: Value,
        confirmed: bool,
    ) -> Result<Value> {
        let remote = self
            .remote(db, name)
            .await?
            .filter(|r| r.ui.app)
            .ok_or_else(|| Error::NotForScreen(name.to_owned()))?;
        if !remote.read_only && !confirmed {
            return Err(Error::Confirm(name.to_owned()));
        }
        self.call(db, &remote.name, args).await
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn the_page_is_the_entry_for_the_address_as_text_or_base64() {
        let r = json!({"contents": [
            {"uri": "ui://other", "text": "no"},
            {"uri": "ui://a", "mimeType": "text/html;profile=mcp-app", "text": "<p>hi</p>",
             "_meta": {"ui": {"csp": {"connectDomains": ["https://api.x"]}, "permissions": {"clipboardWrite": {}}, "prefersBorder": true}}},
        ]});
        let p = page_of(&r, "ui://a").unwrap();
        assert_eq!(p.html, "<p>hi</p>");
        assert_eq!(p.csp["connectDomains"][0], "https://api.x");
        assert!(p.permissions.get("clipboardWrite").is_some());
        assert_eq!(p.prefers_border, Some(true));
        let blob = base64::engine::general_purpose::STANDARD.encode("<b>x</b>");
        let b = page_of(
            &json!({"contents": [{"uri": "ui://b", "blob": blob}]}),
            "ui://zz",
        )
        .unwrap();
        assert_eq!(b.html, "<b>x</b>");
        assert!(b.csp.is_null() && b.permissions.is_null() && b.prefers_border.is_none());
        assert!(page_of(&json!({"contents": []}), "ui://a").is_none());
        assert!(page_of(&json!({"contents": [{"blob": "%%"}]}), "ui://a").is_none());
    }
}
