//! The hub as the loop's way to run a tool on a hand.

use anybot_tools::{BoxFuture, Machines, ToolContext, ToolOutput};
use serde_json::Value;

use crate::Hub;

/// The tools that can run on a hand; every other tool runs on the host.
pub const REMOTE_TOOLS: &[&str] = &[
    "read_file",
    "edit_file",
    "list_dir",
    "search",
    "send_file",
    "shell",
    "terminal",
    "browser",
    "computer",
];

impl Machines for Hub {
    fn remote(&self, tool: &str) -> bool {
        REMOTE_TOOLS.contains(&tool)
    }

    fn run<'a>(
        &'a self,
        machine: i64,
        tool: &'a str,
        args: Value,
        ctx: ToolContext,
    ) -> BoxFuture<'a, ToolOutput> {
        Box::pin(self.call(machine, tool, args, ctx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Timing;
    use anybot_tools::test_support::{AcceptAll, setup};
    use std::sync::Arc;

    #[tokio::test]
    async fn the_file_and_command_tools_may_run_elsewhere_and_the_rest_do_not() {
        let s = setup("machine-remote", 0).await;
        let hub = Hub::new(s.db, Arc::new(AcceptAll), Timing::default());
        for t in [
            "read_file",
            "edit_file",
            "list_dir",
            "search",
            "send_file",
            "shell",
            "terminal",
            "browser",
            "computer",
        ] {
            assert!(hub.remote(t), "{t}");
        }
        for t in [
            "now",
            "recall",
            "web_fetch",
            "use_skill",
            "activity_search",
            "read_result",
            "ask_user",
        ] {
            assert!(!hub.remote(t), "{t}");
        }
    }
}
