//! Tools the model may call: the trait, the toolbox, and the gate seam.
//!
//! The loop knows nothing about what a tool does. It offers the toolbox's
//! tools to the model, and before every run it asks the [`Gate`]:
//!
//! * **#113 (permission gate)** implements [`Gate`]: `check` waits for the
//!   user's decision when it must ask (the chat shows 「等你允許」 for as long
//!   as `check` has not returned) and answers [`Verdict`]; `hides` removes the
//!   tools whose rule says 「一律擋」 from the list the model sees (FR-loop-2).
//!   Install it with [`Toolbox::with_gate`] and [`crate::Agent::with_toolbox`].
//! * **#114 (files and commands)** implements [`Tool`] for each tool and adds
//!   it with [`Toolbox::register`]. A tool that belongs to one of the Bot's
//!   「能做什麼」 switches names it in [`Tool::category`] (`files`, `browser`,
//!   `screen`). A tool that starts a process must stop it when its future is
//!   dropped (`kill_on_drop`) or when `ctx.cancelled()` resolves: both happen
//!   when the user presses stop (FR-loop-16).

mod builtin;
#[cfg(test)]
mod tests;

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use anybot_store::{Db, NewEvent, ViewCtx};
use serde_json::Value;
use tokio::sync::watch;

pub use crate::gate::Permit;
pub use builtin::builtin_tools;
pub(crate) use builtin::utc_text;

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
}

impl ToolOutput {
    /// A successful result.
    pub fn ok(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            is_error: false,
            detail: None,
        }
    }

    /// A failed run; the text says why.
    pub fn error(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            is_error: true,
            detail: None,
        }
    }

    /// The same result with something extra for the steps list.
    #[must_use]
    pub fn with_detail(mut self, detail: Value) -> Self {
        self.detail = Some(detail);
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
}

impl ToolContext {
    /// Show `text` as the output so far under this call's step (a command
    /// that is still running). The caller has already hidden secrets in it.
    pub async fn progress(&self, text: &str) {
        let body = serde_json::json!({ "id": self.call_id, "text": text });
        let mut e = NewEvent::new("tool.progress", "bot", body.to_string());
        e.bot_id = Some(self.bot_id);
        e.thread_id = Some(self.thread_id);
        e.turn_id = Some(self.turn_id);
        e.step = Some(i64::from(self.step));
        // a missed progress line is not worth failing the tool for
        let _ = self.db.append(e).await;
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
    /// What it does, for the model.
    fn description(&self) -> &str;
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
    /// Run it. Dropping the future cancels it.
    fn run(&self, args: Value, ctx: ToolContext) -> BoxFuture<'_, ToolOutput>;
}

/// A call about to run, as the gate sees it.
#[derive(Debug, Clone)]
pub struct GateCall {
    /// The Bot calling.
    pub bot_id: i64,
    /// The thread.
    pub thread_id: i64,
    /// The turn.
    pub turn_id: i64,
    /// The step of the turn (from 1).
    pub step: u32,
    /// The call's id.
    pub call_id: String,
    /// The tool's name.
    pub tool: String,
    /// The tool's `category()`, if it has one.
    pub category: Option<String>,
    /// The arguments.
    pub args: Value,
    /// Turns `true` when the user presses stop; a gate that waits for the
    /// user must stop waiting then.
    pub stop: watch::Receiver<bool>,
}

/// The gate's answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// Run it, with this permit.
    Allow(Permit),
    /// Do not run it; the reason goes to the model as the result.
    Deny(String),
}

/// Decides, before every tool run, whether it may happen.
pub trait Gate: Send + Sync {
    /// Decide on one call. May wait (for the user's decision).
    fn check<'a>(&'a self, call: &'a GateCall) -> BoxFuture<'a, Verdict>;

    /// Whether the call would run at once, with no card and no block: asked
    /// about something an external agent already does by itself, which can
    /// only be stopped, not asked. Judges without waiting or writing.
    fn would_allow<'a>(&'a self, _call: &'a GateCall) -> BoxFuture<'a, bool> {
        Box::pin(async { true })
    }

    /// Whether `tool` is kept from the model entirely for this Bot (a rule
    /// of 「一律擋」). Such a tool is not even in the list it is shown.
    fn hides(&self, _bot_id: i64, _tool: &str) -> bool {
        false
    }

    /// Called before the tools of a Bot are listed, so `hides` can look at
    /// the rules as they are now.
    fn refresh<'a>(&'a self, _bot_id: i64) -> BoxFuture<'a, ()> {
        Box::pin(async {})
    }
}

/// The gate until #113 brings the real one: everything is allowed.
#[derive(Debug, Clone, Copy, Default)]
pub struct AllowAll;

impl Gate for AllowAll {
    fn check<'a>(&'a self, _call: &'a GateCall) -> BoxFuture<'a, Verdict> {
        Box::pin(async { Verdict::Allow(Permit::unchecked()) })
    }
}

/// The registered tools and the gate in front of them.
#[derive(Clone)]
pub struct Toolbox {
    tools: Vec<Arc<dyn Tool>>,
    gate: Arc<dyn Gate>,
}

impl std::fmt::Debug for Toolbox {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let names: Vec<&str> = self.tools.iter().map(|t| t.name()).collect();
        f.debug_struct("Toolbox").field("tools", &names).finish()
    }
}

impl Default for Toolbox {
    /// The built-in tools behind an open gate.
    fn default() -> Self {
        let mut b = Self::empty();
        for t in builtin_tools() {
            b.register(t);
        }
        b
    }
}

impl Toolbox {
    /// No tools, open gate.
    pub fn empty() -> Self {
        Self {
            tools: Vec::new(),
            gate: Arc::new(AllowAll),
        }
    }

    /// Add a tool; one with the same name is replaced.
    pub fn register(&mut self, tool: Arc<dyn Tool>) {
        self.tools.retain(|t| t.name() != tool.name());
        self.tools.push(tool);
    }

    /// Add the file and command tools (`read_file`, `edit_file`, `list_dir`,
    /// `search`, `shell`, `terminal`).
    #[must_use]
    pub fn with_files(mut self, files: &crate::Files) -> Self {
        for t in files.tools() {
            self.register(t);
        }
        self
    }

    /// Put `gate` in front of every tool run.
    #[must_use]
    pub fn with_gate(mut self, gate: Arc<dyn Gate>) -> Self {
        self.gate = gate;
        self
    }

    /// The gate in front of the tools.
    pub fn gate(&self) -> &Arc<dyn Gate> {
        &self.gate
    }

    /// The tool called `name`, if registered.
    pub fn find(&self, name: &str) -> Option<Arc<dyn Tool>> {
        self.tools.iter().find(|t| t.name() == name).cloned()
    }

    /// The tools this Bot may be shown: its switches allow them and the gate
    /// does not hide them (FR-loop-2).
    pub async fn offered(&self, db: &Db, bot_id: i64) -> Vec<Arc<dyn Tool>> {
        let mut out = Vec::new();
        self.gate.refresh(bot_id).await;
        for t in &self.tools {
            if self.gate.hides(bot_id, t.name()) {
                continue;
            }
            if let Some(cat) = t.category() {
                let ctx = ViewCtx {
                    bot: Some(bot_id),
                    device: None,
                };
                let on = db.get_setting(&format!("bot.tools.{cat}"), ctx).await;
                if !on.is_ok_and(|(v, _)| v.as_bool() == Some(true)) {
                    continue;
                }
            }
            out.push(t.clone());
        }
        out
    }
}

/// `text` cut to [`MAX_RESULT_CHARS`], with a note when it was cut.
pub fn clip(text: &str) -> String {
    // a tool that already cut its output (head, note, tail) may run a little over
    if text.chars().count() <= MAX_RESULT_CHARS + CUT_NOTE_ROOM {
        return text.to_owned();
    }
    let head: String = text.chars().take(MAX_RESULT_CHARS).collect();
    format!("{head}\n{}", crate::words::CLIPPED)
}
