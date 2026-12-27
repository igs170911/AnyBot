//! The `browser` tool: one tool, the action in `args.action`.

use std::sync::Arc;

use anybot_tools::{BoxFuture, Note, PermitCheck, Tool, ToolContext, ToolOutput};
use serde_json::{Value, json};

use crate::act;
use crate::error::Error;
use crate::pool::Browser;
use crate::words;

/// The names of the actions, in the order the model reads them.
pub const ACTIONS: &[&str] = &[
    "open",
    "read",
    "screenshot",
    "tabs",
    "back",
    "click",
    "hover",
    "type",
    "press",
    "select",
    "scroll",
    "upload",
    "download",
    "dialog",
    "wait",
    "eval",
    "sent",
];

/// The model's schema of the arguments.
pub fn schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "action": { "type": "string", "enum": ACTIONS },
            "url": { "type": "string", "description": "open: the address; download: the link" },
            "new_tab": { "type": "boolean", "description": "open: in another tab" },
            "profile": { "type": "string", "description": "open: login profile (default: own)" },
            "tab": { "type": "integer", "description": "from tabs (default: current)" },
            "mode": { "type": "string", "enum": ["text", "elements", "table", "find"], "description": "read (default text)" },
            "query": { "type": "string", "description": "read find: the word" },
            "from": { "type": "integer", "description": "read: go on from" },
            "boxes": { "type": "boolean", "description": "screenshot: numbers (default true)" },
            "show": { "type": "boolean", "description": "screenshot: also put it into the chat: as proof of a page change, or when the user asks to see the page" },
            "id": { "type": "integer", "description": "element number [n] from read" },
            "text": { "type": "string", "description": "the element's text (no id); wait: until it shows" },
            "value": { "type": "string", "description": "type: the text; select: the option" },
            "secret": { "type": "integer", "description": "type: a saved login, card or contact number (vault_list) filled in instead of value, unseen by you" },
            "field": { "type": "string", "description": "type with secret: username, password, otp; number, expiry, cvv, holder; name, phone, email, address. Without id or text the field is found" },
            "clear": { "type": "boolean", "description": "type: empty it first (default true)" },
            "submit": { "type": "boolean", "description": "type: then Enter" },
            "key": { "type": "string", "description": "press: e.g. Enter, Tab, Escape, ctrl+a" },
            "direction": { "type": "string", "enum": ["down", "up", "top", "bottom"] },
            "path": { "type": "string", "description": "upload: the file; download: save as" },
            "accept": { "type": "boolean", "description": "dialog: accept or dismiss" },
            "prompt": { "type": "string", "description": "dialog: the answer to a prompt" },
            "seconds": { "type": "number", "description": "wait: at most 60 (text: default 20)" },
            "js": { "type": "string", "description": "eval: an expression that only reads" }
        },
        "required": ["action"]
    })
}

/// What the model reads for a failure.
pub fn model_text(e: &Error) -> String {
    match e {
        Error::NoBrowser => words::NO_BROWSER.to_owned(),
        Error::UsernsBlocked => words::USERNS_BLOCKED.to_owned(),
        Error::Launch(why) => words::launch_failed(why),
        Error::Dialog => words::DIALOG_OPEN.to_owned(),
        Error::NoTab => words::NO_TAB.to_owned(),
        Error::NoSuchTab(n) => words::no_such_tab(*n),
        Error::NotAssigned(name) => words::no_such_profile(name),
        Error::NoElement(what, by_id) => words::no_element(what, *by_id),
        Error::Other(text) => text.clone(),
        other => words::failed(&other.to_string()),
    }
}

struct BrowserTool {
    browser: Browser,
}

impl Browser {
    /// A person's desktop is on this computer: web pages are done in the browser on it, where their logins are, and the
    /// `browser` tool is not offered while this computer is the only one (12-12 the user: 「都用桌面的就好」, two
    /// browsers meant logging in twice), or drives that one itself once they let it (12-27). Its search and fetch stay.
    #[must_use]
    pub fn on_a_desktop(self, yes: bool) -> Self {
        self.inner
            .desktop_first
            .store(yes, std::sync::atomic::Ordering::Relaxed);
        self
    }

    /// Whether web pages are done on the person's desktop instead.
    pub(crate) fn desktop_first(&self) -> bool {
        self.inner
            .desktop_first
            .load(std::sync::atomic::Ordering::Relaxed)
    }
}

const NOTES: &[Note] = &[
    Note::plain(words::NOTE_READ),
    Note::plain(words::NOTE_REREAD),
    Note::with(&["web_fetch"], words::NOTE_FETCH),
    Note::plain(words::NOTE_LOGIN),
    Note::with(&["hand_over_computer"], words::NOTE_HANDOFF),
];

impl Tool for BrowserTool {
    fn name(&self) -> &str {
        "browser"
    }
    fn description(&self) -> &str {
        words::BROWSER_DESC
    }
    fn notes(&self) -> &[Note] {
        NOTES
    }
    fn schema(&self) -> Value {
        schema()
    }
    fn one_at_a_time(&self) -> bool {
        true
    }
    fn category(&self) -> Option<&str> {
        Some("browser")
    }
    /// Without a browser installed the tool is not offered (FR-set-35).
    fn ready(&self) -> bool {
        match self.browser.person_chrome() {
            // web pages are done in the person's own Chrome, once they let it be driven
            Some(allowed) => allowed,
            None => self.browser.could_get(),
        }
    }
    /// On a hand nobody else says that a turn is over: its tabs close as they do on the host (FR-br-4).
    fn turn_ended(&self, bot_id: i64, thread_id: i64, turn_id: i64) -> BoxFuture<'_, ()> {
        let owner = crate::Owner {
            bot_id,
            thread_id,
            turn_id,
        };
        Box::pin(async move { self.browser.end_turn(owner).await })
    }
    fn run(&self, args: Value, ctx: ToolContext) -> BoxFuture<'_, ToolOutput> {
        Box::pin(async move {
            // the person may be driving this tab (FR-br-14): the step waits for the hand-back
            self.browser.wait_released(&ctx).await;
            match act::dispatch(&self.browser, &args, &ctx).await {
                Ok(out) => out,
                Err(e) => ToolOutput::error(model_text(&e)),
            }
        })
    }
}

impl Browser {
    /// The `browser` tool, behind the permit check.
    pub fn tools(&self, check: &Arc<dyn PermitCheck>) -> Vec<Arc<dyn Tool>> {
        let tool: Arc<dyn Tool> = Arc::new(BrowserTool {
            browser: self.clone(),
        });
        let fetch: Arc<dyn Tool> =
            Arc::new(crate::fetch::WebFetch::new(self.gate()).with_browser(self.clone()));
        let search: Arc<dyn Tool> = Arc::new(crate::search::WebSearch::new(self.clone()));
        anybot_tools::guarded(vec![tool, fetch, search], check)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // #670: a captcha in the Bot's own tab is handed over with that tab, not left to a plain question
    #[test]
    fn a_login_or_captcha_in_the_tab_is_handed_over_with_the_tab_open() {
        let hand = NOTES
            .iter()
            .find(|n| n.needs == ["hand_over_computer"])
            .map(|n| n.text)
            .unwrap_or_default();
        assert!(hand.contains("where 寫 browser") && hand.contains("done_when"));
        assert!(NOTES.iter().all(|n| !n.text.contains("ask_user")));
    }
}
