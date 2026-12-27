//! One tool the model can call, what it returns and what it may know about where it runs.

use std::future::Future;
use std::pin::Pin;

use anybot_core::tool_error::ToolErrorKind;
use anybot_store::{Db, NewEvent};
use serde_json::Value;
use tokio::sync::watch;

use crate::{Note, Permit};

/// Longest result handed to the model, in characters.
pub const MAX_RESULT_CHARS: usize = 20_000;

/// Room for the note a tool writes where it cut its own output.
const CUT_NOTE_ROOM: usize = 300;

/// A boxed future, so the traits can be used as `dyn`.
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// What a tool run came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolOutput {
    /// What the model gets back.
    pub text: String,
    /// Whether the run failed.
    pub is_error: bool,
    /// What the steps list shows besides the text (a diff of an edit); the
    /// model never sees it.
    pub detail: Option<Value>,
    /// Optional explicit failure classification (`INV-err-1`); when `None` on
    /// an error, the turn engine classifies from `outcome` and `text`.
    pub error_kind: Option<ToolErrorKind>,
}

impl ToolOutput {
    /// A successful result.
    pub fn ok(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            is_error: false,
            detail: None,
            error_kind: None,
        }
    }

    /// A failed run; the text says why.
    pub fn error(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            is_error: true,
            detail: None,
            error_kind: None,
        }
    }

    /// A failed run with an explicit structured error category (`INV-err-1`).
    pub fn error_with_kind(kind: ToolErrorKind, text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            is_error: true,
            detail: None,
            error_kind: Some(kind),
        }
    }

    /// The same result with something extra for the steps list.
    #[must_use]
    pub fn with_detail(mut self, detail: Value) -> Self {
        self.detail = Some(detail);
        self
    }

    /// Tag an error result with an explicit failure category.
    #[must_use]
    pub fn with_error_kind(mut self, kind: ToolErrorKind) -> Self {
        self.is_error = true;
        self.error_kind = Some(kind);
        self
    }
}

/// What a running tool may know about where it runs.
#[derive(Debug, Clone)]
pub struct ToolContext {
    /// The database.
    pub db: Db,
    /// The Bot calling.
    pub bot_id: i64,
    /// The thread it runs in.
    pub thread_id: i64,
    /// The turn.
    pub turn_id: i64,
    /// The step of the turn this call belongs to.
    pub step: u32,
    /// The id of this call.
    pub call_id: String,
    /// Turns `true` when the user presses stop.
    pub stop: watch::Receiver<bool>,
    /// What the gate handed over with its 「allow」 (NFR-gate-1): signed for
    /// this call, so a tool that runs on another machine can show it there.
    pub permit: Permit,
    /// The model the result goes to takes pictures (not known to refuse them): a tool may answer with one (#697).
    pub sees: bool,
    /// The items of the array [`Tool::items_field`] names, as the model writes them (before the call is complete); `None` when the call is not being written live.
    pub more: Option<crate::Items>,
}

impl ToolContext {
    /// Show `text` as the output so far under this call's step (a command
    /// that is still running). The caller has already hidden secrets in it.
    pub async fn progress(&self, text: &str) {
        let body = serde_json::json!({ "id": self.call_id, "text": text });
        // a missed progress line is not worth failing the tool for
        let _ = self.emit("tool.progress", &body).await;
    }

    /// Write an event of this call's step (a card, the work notes).
    pub async fn emit(&self, kind: &str, body: &Value) -> anybot_store::Result<u64> {
        let mut e = NewEvent::new(kind, "bot", body.to_string());
        e.bot_id = Some(self.bot_id);
        e.thread_id = Some(self.thread_id);
        e.turn_id = Some(self.turn_id);
        e.step = Some(i64::from(self.step));
        self.db.append(e).await
    }

    /// Resolves when the user presses stop; never otherwise.
    pub async fn cancelled(&mut self) {
        if self.stop.wait_for(|v| *v).await.is_err() {
            std::future::pending::<()>().await;
        }
    }
}

/// One tool the model can call.
pub trait Tool: Send + Sync {
    /// Function name the model uses.
    fn name(&self) -> &str;
    /// What it is for, in one line, for the model.
    fn description(&self) -> &str;
    /// What is worth knowing besides (3 to 6 notes); the toolbox writes the
    /// ones whose tools this Bot has under the description.
    fn notes(&self) -> &[Note] {
        &[]
    }
    /// JSON schema of the arguments.
    fn schema(&self) -> Value;
    /// The Bot switch that allows it (`files`, `browser`, `screen`); `None`
    /// for a tool every Bot may use.
    fn category(&self) -> Option<&str> {
        None
    }
    /// What it does to the world, for the count of what a task did:
    /// `read`, `write`, `run` or `send`; `None` for a tool that is none of
    /// these.
    fn kind(&self) -> Option<&'static str> {
        None
    }
    /// Whether it can work on this computer (the browser tool needs a browser
    /// installed); one that cannot is not offered while this computer is the
    /// only machine (FR-set-35).
    fn ready(&self) -> bool {
        true
    }
    /// The array member of the arguments whose items the tool can take one by one while the model is still writing the call (`ctx.more`). Only a tool whose permission check does not depend on the items, and that asks the gate for each item itself, may name one.
    fn items_field(&self, _args: &Value) -> Option<&'static str> {
        None
    }
    /// Whether its calls work one thing every call shares (the screen and its one mouse, the one browser page): the
    /// calls of one step then run one after another in the order asked, never side by side.
    fn one_at_a_time(&self) -> bool {
        false
    }
    /// Turn `turn` of conversation `thread` is over: put away what the tool left open for it (a browser's tabs).
    fn turn_ended(&self, _bot: i64, _thread: i64, _turn: i64) -> BoxFuture<'_, ()> {
        Box::pin(async {})
    }
    /// Run it. Dropping the future cancels it.
    fn run(&self, args: Value, ctx: ToolContext) -> BoxFuture<'_, ToolOutput>;
}

/// Whether [`clip`] would cut `text`.
pub fn clipped(text: &str) -> bool {
    // a tool that already cut its output (head, note, tail) may run a little over
    text.chars().count() > MAX_RESULT_CHARS + CUT_NOTE_ROOM
}

/// `text` cut to [`MAX_RESULT_CHARS`], with a note when it was cut.
pub fn clip(text: &str) -> String {
    if !clipped(text) {
        return text.to_owned();
    }
    let head: String = text.chars().take(MAX_RESULT_CHARS).collect();
    format!("{head}\n{}", crate::words::CLIPPED)
}

#[cfg(test)]
#[path = "tool_tests.rs"]
mod tests;
