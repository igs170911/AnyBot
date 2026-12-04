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
            "url": { "type": "string", "description": "open: the address (https:// if left out); download: a link to save" },
            "new_tab": { "type": "boolean", "description": "open: use another tab instead of the current one" },
            "profile": { "type": "string", "description": "open: the profile (login data) to use; default is this Bot's own" },
            "tab": { "type": "integer", "description": "tab number from tabs (default: the current one)" },
            "mode": { "type": "string", "enum": ["text", "elements", "table", "find"], "description": "read: what to read (default text)" },
            "query": { "type": "string", "description": "read with mode find: the word to look for" },
            "boxes": { "type": "boolean", "description": "screenshot: draw numbered boxes on elements (default true)" },
            "id": { "type": "integer", "description": "the number [n] of the element from read" },
            "text": { "type": "string", "description": "the visible text of the element, when there is no id" },
            "value": { "type": "string", "description": "type: what to put in the field; select: the option" },
            "secret": { "type": "integer", "description": "type: the number of a saved login, card or contact (from vault_list) to fill in instead of value; you never see what it holds" },
            "field": { "type": "string", "description": "type with secret: which part (username, password or otp for a login; number, expiry, cvv, holder for a card; name, phone, email, address for a contact). Without id or text the field is found on the page" },
            "clear": { "type": "boolean", "description": "type: empty the field first (default true)" },
            "submit": { "type": "boolean", "description": "type: press Enter afterwards" },
            "key": { "type": "string", "description": "press: a key such as Enter, Tab, Escape, ArrowDown" },
            "direction": { "type": "string", "enum": ["down", "up", "top", "bottom"], "description": "scroll" },
            "path": { "type": "string", "description": "upload: the file to send; download: the file name to save as" },
            "accept": { "type": "boolean", "description": "dialog: accept (true) or dismiss (false)" },
            "prompt": { "type": "string", "description": "dialog: the text to answer a prompt with" },
            "seconds": { "type": "number", "description": "wait: how long (at most 60)" },
            "js": { "type": "string", "description": "eval: an expression that only reads from the page" }
        },
        "required": ["action"]
    })
}

/// What the model reads for a failure.
pub fn model_text(e: &Error) -> String {
    match e {
        Error::NoBrowser => words::NO_BROWSER.to_owned(),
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

const NOTES: &[Note] = &[
    Note::plain(words::NOTE_READ),
    Note::plain(words::NOTE_REREAD),
    Note::with(&["web_fetch"], words::NOTE_FETCH),
    Note::with(&["web_search"], words::NOTE_SEARCH),
    Note::plain(words::NOTE_LOGIN),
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
    fn category(&self) -> Option<&str> {
        Some("browser")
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
