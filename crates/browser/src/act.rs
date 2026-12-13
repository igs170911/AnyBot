//! What each action of the `browser` tool does, and what is reported after a
//! step that may have changed the page (FR-br-6).

use std::collections::HashSet;
use std::time::Duration;

use anybot_tools::{ToolContext, ToolOutput};
use serde_json::Value;

use crate::error::{Error, Result};
use crate::page::Page;
use crate::pool::Browser;
use crate::words;

mod data;
mod nav;
mod secret;
mod see;
mod step;
pub(crate) use nav::{normalize, open_wait};
#[cfg(test)]
mod tests;

/// Longest a step waits for the page to settle (FR-br-6).
pub const SETTLE_MAX: Duration = Duration::from_secs(4);
/// Most characters of new text reported after a step.
const NEW_TEXT_MAX: usize = 800;

/// A string argument that is there and not empty.
pub fn arg<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args.get(key)
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
}

/// A number argument.
pub fn num(args: &Value, key: &str) -> Option<f64> {
    args.get(key).and_then(Value::as_f64)
}

/// A whole-number argument.
pub fn int(args: &Value, key: &str) -> Option<u64> {
    args.get(key).and_then(Value::as_u64)
}

/// A page's address, title and lines of text, as it was before a step.
pub struct Snapshot {
    url: String,
    title: String,
    lines: HashSet<String>,
}

impl Snapshot {
    /// Look at `page` now; a page that cannot be read gives an empty snapshot.
    pub async fn of(page: &Page) -> Self {
        let v = page.evaluate(LOOK).await.unwrap_or(Value::Null);
        Self::parse(&v)
    }

    /// The snapshot of what [`LOOK`] gave: address, title and text.
    pub fn parse(v: &Value) -> Self {
        let s = |i: usize| v.get(i).and_then(Value::as_str).unwrap_or("").to_owned();
        Self {
            url: s(0),
            title: s(1),
            lines: s(2).lines().map(|l| l.trim().to_owned()).collect(),
        }
    }

    /// Whether the page is not the one `before` was: another address or title, or a line that came or went.
    pub fn moved_since(&self, before: &Self) -> bool {
        self.url != before.url || self.title != before.title || self.lines != before.lines
    }

    /// The address and the title.
    pub fn address_title(&self) -> (String, String) {
        (self.url.clone(), self.title.clone())
    }

    /// What changed from `before` to this one: the address, the title and the text that is new.
    pub fn changes_since(&self, before: &Self) -> String {
        let now = self;
        let mut parts = Vec::new();
        if now.url != before.url {
            parts.push(words::now_at(&now.url));
        }
        if now.title != before.title {
            parts.push(words::title_now(&now.title));
        }
        let mut fresh: Vec<&str> = now
            .lines
            .iter()
            .filter(|l| !l.is_empty() && !before.lines.contains(*l))
            .map(String::as_str)
            .collect();
        fresh.sort_unstable();
        let joined = fresh.join("\n");
        if !joined.is_empty() {
            let cut: String = joined.chars().take(NEW_TEXT_MAX).collect();
            parts.push(words::new_text(&cut));
        }
        if parts.is_empty() {
            words::NO_CHANGE.to_owned()
        } else {
            parts.join("\n")
        }
    }
}

/// The script a snapshot is made of: address, title, text.
pub const LOOK: &str =
    "[location.href, document.title, (document.body && document.body.innerText) || '']";

/// What changed on `page` since `before`: the address, the title and the text that is new.
pub async fn changes(page: &Page, before: &Snapshot) -> String {
    Snapshot::of(page).await.changes_since(before)
}

/// Wait for the page to settle and say what changed; a dialog that opened is the thing to report.
pub async fn report(page: &Page, before: &Snapshot) -> String {
    page.settle(SETTLE_MAX).await;
    if let Some(d) = page.state().dialog() {
        return words::dialog_opened(&d.kind, &d.message);
    }
    let mut out = changes(page, before).await;
    for why in page.state().take_blocked() {
        out.push('\n');
        out.push_str(&why);
    }
    out
}

/// The system browser (Safari, Firefox) this call goes to, when the machine has no Chromium-family
/// one: an `open` finds out (asking the person once), and the calls after it follow that.
async fn system_for(
    browser: &Browser,
    action: &str,
    ctx: &ToolContext,
) -> Result<Option<crate::sys::Kind>> {
    if browser.executable().is_some() {
        return Ok(None);
    }
    if action == "open" && !browser.system_open().await {
        return match browser.pick(ctx).await? {
            crate::provide::Got::System(kind) => Ok(Some(kind)),
            crate::provide::Got::Exe(_) => Ok(None),
        };
    }
    Ok(match browser.system_open().await {
        true => browser.system_kind(),
        false => None,
    })
}

/// Run the action `args.action` names.
pub async fn dispatch(browser: &Browser, args: &Value, ctx: &ToolContext) -> Result<ToolOutput> {
    let action = arg(args, "action").unwrap_or("open");
    if let Some(kind) = system_for(browser, action, ctx).await? {
        return crate::sys::run(browser, kind, action, args, ctx).await;
    }
    match action {
        "open" | "back" | "tabs" | "wait" => nav::run(browser, action, args, ctx).await,
        "read" | "screenshot" => see::run(browser, action, args, ctx).await,
        "click" | "hover" | "type" | "press" | "select" | "scroll" | "dialog" => {
            step::run(browser, action, args, ctx).await
        }
        "upload" | "download" | "eval" => data::run(browser, action, args, ctx).await,
        "sent" => Ok(ToolOutput::ok(crate::send::sent(browser, args, ctx).await?)),
        other => Err(Error::Other(words::bad_action(other))),
    }
}
