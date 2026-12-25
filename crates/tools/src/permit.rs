//! The permit (NFR-gate-1) as a tool is run with it, and the check every tool
//! that acts makes before it runs (NFR-files-6, NFR-sys-15). The gate signs
//! permits and implements [`PermitCheck`] (`anybot-gate`); a tool crate puts
//! its tools behind [`guarded`], so a permit the gate did not sign for this
//! very call (another tool, other arguments, too old, made up) is refused.

use std::sync::Arc;

use serde_json::Value;

use crate::{BoxFuture, Tool, ToolContext, ToolOutput, Wraps};

#[cfg(test)]
mod tests;

/// A permit to run one call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Permit {
    token: String,
    boxed: bool,
}

impl Permit {
    /// A permit holding `token`, as the gate that signed it hands it out. A
    /// token nobody signed never passes a [`PermitCheck`].
    pub fn signed(token: String) -> Self {
        Self {
            token,
            boxed: false,
        }
    }

    /// Like [`Permit::signed`], for a call that may only run in the box
    /// ([`crate::Sandbox::boxed`]). The signature says so too.
    pub fn boxed(token: String) -> Self {
        Self { token, boxed: true }
    }

    /// Whether the call may only run in the box.
    pub fn is_boxed(&self) -> bool {
        self.boxed
    }

    /// The signed text, for handing to another machine.
    pub fn token(&self) -> &str {
        &self.token
    }

    /// A permit nobody signed, for tests that run a tool without a gate.
    #[cfg(any(test, feature = "test-support"))]
    pub fn unchecked() -> Self {
        Self {
            token: String::new(),
            boxed: false,
        }
    }
}

/// Checks that a permit was signed for exactly this call.
pub trait PermitCheck: Send + Sync {
    /// `Ok` when `ctx.permit` was given by the gate for running `tool` with
    /// `args` for `ctx.bot_id`'s call `ctx.call_id`, and has not run out;
    /// otherwise why not (for the model).
    fn verify(&self, tool: &str, args: &Value, ctx: &ToolContext) -> Result<(), String>;
}

/// Refuses every permit: what a tool crate checks with until it is given the
/// gate's checker, so a tool never runs unchecked by mistake.
#[derive(Debug, Clone, Copy, Default)]
pub struct RefuseAll;

impl PermitCheck for RefuseAll {
    fn verify(&self, _tool: &str, _args: &Value, _ctx: &ToolContext) -> Result<(), String> {
        Err(crate::words::NO_CHECKER.to_owned())
    }
}

/// `tool`, checking the permit with `check` before every run.
struct Guarded {
    tool: Arc<dyn Tool>,
    check: Arc<dyn PermitCheck>,
}

impl Wraps for Guarded {
    fn inner(&self) -> &dyn Tool {
        self.tool.as_ref()
    }
    fn run_wrapped(&self, args: Value, ctx: ToolContext) -> BoxFuture<'_, ToolOutput> {
        if let Err(why) = self.check.verify(self.tool.name(), &args, &ctx) {
            let text = crate::words::refused_permit(&why);
            return Box::pin(async move { ToolOutput::error(text) });
        }
        // checked as sent; then taken the way models really write it
        match crate::args::coerce(&self.tool.schema(), args) {
            Ok(args) => self.tool.run(args, ctx),
            Err(why) => Box::pin(async move { ToolOutput::error(why) }),
        }
    }
}

/// Every tool of `tools` behind the permit check `check`.
pub fn guarded(tools: Vec<Arc<dyn Tool>>, check: &Arc<dyn PermitCheck>) -> Vec<Arc<dyn Tool>> {
    tools
        .into_iter()
        .map(|tool| {
            Arc::new(Guarded {
                tool,
                check: check.clone(),
            }) as Arc<dyn Tool>
        })
        .collect()
}
