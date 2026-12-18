//! The permit (NFR-gate-1) as a tool is run with it, and the check every tool
//! that acts makes before it runs (NFR-files-6, NFR-sys-15). The gate signs
//! permits and implements [`PermitCheck`] (`anybot-gate`); a tool crate puts
//! its tools behind [`guarded`], so a permit the gate did not sign for this
//! very call (another tool, other arguments, too old, made up) is refused.

use std::sync::Arc;

use serde_json::Value;

use crate::{BoxFuture, Tool, ToolContext, ToolOutput};

#[cfg(test)]
mod tests;

/// A permit to run one call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Permit {
    token: String,
}

impl Permit {
    /// A permit holding `token`, as the gate that signed it hands it out. A
    /// token nobody signed never passes a [`PermitCheck`].
    pub fn signed(token: String) -> Self {
        Self { token }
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

impl Tool for Guarded {
    fn name(&self) -> &str {
        self.tool.name()
    }
    fn description(&self) -> &str {
        self.tool.description()
    }
    fn notes(&self) -> &[crate::Note] {
        self.tool.notes()
    }
    fn schema(&self) -> Value {
        self.tool.schema()
    }
    fn category(&self) -> Option<&str> {
        self.tool.category()
    }
    fn kind(&self) -> Option<&'static str> {
        self.tool.kind()
    }
    fn ready(&self) -> bool {
        self.tool.ready()
    }
    fn one_at_a_time(&self) -> bool {
        self.tool.one_at_a_time()
    }
    fn items_field(&self, args: &Value) -> Option<&'static str> {
        self.tool.items_field(args)
    }
    fn run(&self, args: Value, ctx: ToolContext) -> BoxFuture<'_, ToolOutput> {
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
