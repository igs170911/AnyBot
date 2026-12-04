//! Where a tool runs when it is not on the host: the seam the conversation loop uses to send a call to a hand (FR-mach-11, FR-mach-14).
//!
//! The loop finds the machine of each call (the one named in `args.machine`, or
//! the conversation's current one) and puts it in `args.machine`; the gate
//! judges the call with it. [`Machines::run`] then runs the call there instead
//! of on the host.

use serde_json::Value;

use crate::{BoxFuture, ToolContext, ToolOutput};

/// The name of the tool that switches machines; it is offered only when there is another machine.
pub const USE_MACHINE: &str = "use_machine";

/// The machines other than the host.
pub trait Machines: Send + Sync {
    /// Whether the tool `tool` can run on another machine (`read_file`,
    /// `shell`…); the others always run on the host.
    fn remote(&self, tool: &str) -> bool;

    /// Run `tool` on the hand `machine` (a row id of `machines`) and give back
    /// what it said; a hand that is offline answers at once.
    fn run<'a>(
        &'a self,
        machine: i64,
        tool: &'a str,
        args: Value,
        ctx: ToolContext,
    ) -> BoxFuture<'a, ToolOutput>;
}

/// No hands: every tool runs on the host.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoMachines;

impl Machines for NoMachines {
    fn remote(&self, _tool: &str) -> bool {
        false
    }

    fn run<'a>(
        &'a self,
        _machine: i64,
        _tool: &'a str,
        _args: Value,
        _ctx: ToolContext,
    ) -> BoxFuture<'a, ToolOutput> {
        Box::pin(async { ToolOutput::error(crate::words::NO_MACHINES) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn without_hands_nothing_runs_elsewhere() {
        let s = crate::test_support::setup("tools-no-machines", 0).await;
        let (ctx, _stop) = s.ctx("c1");
        assert!(!NoMachines.remote("shell"));
        let out = NoMachines.run(2, "shell", Value::Null, ctx).await;
        assert!(out.is_error);
    }
}
