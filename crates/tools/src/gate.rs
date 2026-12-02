//! The seam of the permission gate: the call it judges, its verdict and the trait the loop asks.

use serde_json::Value;
use tokio::sync::watch;

use crate::{BoxFuture, Permit};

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

    /// The user sent a message to `thread_id` (a new one or an interjection):
    /// what they refused in this thread so far is forgotten, so the same
    /// action is asked about again (FR-gate-16).
    fn user_spoke(&self, _thread_id: i64) {}

    /// Called before the tools of a Bot are listed, so `hides` can look at
    /// the rules as they are now.
    fn refresh<'a>(&'a self, _bot_id: i64) -> BoxFuture<'a, ()> {
        Box::pin(async {})
    }
}

/// The gate a [`Toolbox`](crate::Toolbox) has until it is given the real
/// one: it refuses every call, so nothing runs without the permission gate.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoGate;

impl Gate for NoGate {
    fn check<'a>(&'a self, _call: &'a GateCall) -> BoxFuture<'a, Verdict> {
        Box::pin(async { Verdict::Deny(crate::words::NO_GATE.to_owned()) })
    }
}
