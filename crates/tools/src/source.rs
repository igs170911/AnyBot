//! Tools that come and go while the program runs (the tools of the MCP servers a person connected).

use std::sync::Arc;

use anybot_store::Db;

use crate::{BoxFuture, Tool};

/// The prefix of the name of a tool that comes from an MCP server: `mcp__<server>__<tool>`.
pub const MCP_PREFIX: &str = "mcp__";

/// What the permission gate sees as the category of an MCP tool that says it only reads (`readOnlyHint`):
/// with no rule about it the gate lets it run without asking.
pub const MCP_READ_ONLY: &str = "mcp_read";

/// A place the toolbox gets tools from besides the ones registered at start-up.
pub trait ToolSource: Send + Sync {
    /// The tools this Bot may be offered; the toolbox still leaves out the ones the gate hides.
    fn tools_for<'a>(&'a self, db: &'a Db, bot_id: i64) -> BoxFuture<'a, Vec<Arc<dyn Tool>>>;

    /// The tool called `name`, as far as this source knows it right now.
    fn find(&self, name: &str) -> Option<Arc<dyn Tool>>;
}

/// The category the gate is told for a call of `tool`: its own, or [`MCP_READ_ONLY`] for an MCP tool that only reads.
pub fn gate_category(tool: &dyn Tool) -> Option<String> {
    if tool.name().starts_with(MCP_PREFIX) && tool.kind() == Some("read") {
        return Some(MCP_READ_ONLY.to_owned());
    }
    tool.category().map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;
    use crate::{ToolContext, ToolOutput};

    struct T(&'static str, Option<&'static str>, Option<&'static str>);

    impl Tool for T {
        fn name(&self) -> &str {
            self.0
        }
        fn description(&self) -> &str {
            "d"
        }
        fn schema(&self) -> Value {
            json!({})
        }
        fn category(&self) -> Option<&str> {
            self.1
        }
        fn kind(&self) -> Option<&'static str> {
            self.2
        }
        fn run(&self, _a: Value, _c: ToolContext) -> BoxFuture<'_, ToolOutput> {
            Box::pin(async { ToolOutput::ok("") })
        }
    }

    #[test]
    fn only_a_read_only_mcp_tool_gets_the_quiet_category() {
        let cat = |t: &T| gate_category(t);
        assert_eq!(
            cat(&T("mcp__a__b", None, Some("read"))).as_deref(),
            Some(MCP_READ_ONLY)
        );
        assert_eq!(cat(&T("mcp__a__b", None, Some("run"))), None);
        assert_eq!(
            cat(&T("read_file", Some("files"), Some("read"))).as_deref(),
            Some("files")
        );
    }
}
