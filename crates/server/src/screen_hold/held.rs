//! The computer tool, on this computer and on a hand, behind the host's hold on the screen.

use std::sync::Arc;

use anybot_browser::Browser;
use anybot_store::HOST_ID;
use anybot_tools::{BoxFuture, Machines, Note, Tool, ToolContext, ToolOutput};
use serde_json::Value;

use super::{Pass, ScreenHold};

/// A tool that asks the hold of the host's own screen before it acts.
pub(crate) struct HeldComputer {
    inner: Arc<dyn Tool>,
    hold: ScreenHold,
}

impl HeldComputer {
    /// `inner` behind `hold`.
    pub(crate) fn wrap(inner: Arc<dyn Tool>, hold: &ScreenHold) -> Arc<dyn Tool> {
        Arc::new(Self {
            inner,
            hold: hold.clone(),
        })
    }
}

impl Tool for HeldComputer {
    fn name(&self) -> &str {
        self.inner.name()
    }
    fn description(&self) -> &str {
        self.inner.description()
    }
    fn notes(&self) -> &[Note] {
        self.inner.notes()
    }
    fn schema(&self) -> Value {
        self.inner.schema()
    }
    fn category(&self) -> Option<&str> {
        self.inner.category()
    }
    fn kind(&self) -> Option<&'static str> {
        self.inner.kind()
    }
    fn ready(&self) -> bool {
        self.inner.ready()
    }
    fn run(&self, args: Value, ctx: ToolContext) -> BoxFuture<'_, ToolOutput> {
        Box::pin(async move {
            match self.hold.pass(HOST_ID, &args, &ctx).await {
                Pass::Go => self.inner.run(args, ctx).await,
                Pass::Refused(why) => ToolOutput::error(why),
                Pass::GaveBack => ToolOutput::ok(anybot_screen::given_back()),
            }
        })
    }
}

/// The hands (`M` is the hub; tests put another [`Machines`] there), with the computer tool of a hand behind the hold the host keeps for its screen,
/// and the browser tool of a hand waiting while the person drives the tab (the host keeps that, too).
pub(crate) struct HeldMachines<M> {
    inner: M,
    hold: ScreenHold,
    browser: Browser,
}

impl<M> HeldMachines<M> {
    /// `inner` (the hub) behind `hold` and the person's hands on the tab of `browser`.
    pub(crate) fn new(inner: M, hold: &ScreenHold, browser: &Browser) -> Self {
        Self {
            inner,
            hold: hold.clone(),
            browser: browser.clone(),
        }
    }
}

impl<M: Machines> Machines for HeldMachines<M> {
    fn remote(&self, tool: &str) -> bool {
        self.inner.remote(tool)
    }

    fn run<'a>(
        &'a self,
        machine: i64,
        tool: &'a str,
        args: Value,
        ctx: ToolContext,
    ) -> BoxFuture<'a, ToolOutput> {
        Box::pin(async move {
            if tool == "browser" {
                self.browser.wait_released(&ctx).await;
            }
            if tool == "computer" {
                match self.hold.pass(machine, &args, &ctx).await {
                    Pass::Go => {}
                    Pass::Refused(why) => return ToolOutput::error(why),
                    Pass::GaveBack => return ToolOutput::ok(anybot_screen::given_back()),
                }
            }
            self.inner.run(machine, tool, args, ctx).await
        })
    }
}

#[cfg(test)]
mod tests;
