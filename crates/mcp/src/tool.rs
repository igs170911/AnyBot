//! One tool of an MCP server as a [`Tool`] a Bot can call.

use std::sync::Arc;

use anybot_tools::{BoxFuture, Tool, ToolContext, ToolOutput};
use serde_json::{Value, json};

use crate::output::to_output;
use crate::slot::Slot;
use crate::words;

/// What a server says about one of its tools (`tools/list`).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Remote {
    /// The name the server knows it by.
    pub name: String,
    pub description: String,
    pub input_schema: Value,
    /// `annotations.readOnlyHint`.
    pub read_only: bool,
}

impl Remote {
    /// Read a tool of a `tools/list` answer; `None` when it has no name.
    pub(crate) fn from_json(v: &Value) -> Option<Self> {
        let name = v.get("name")?.as_str()?.to_owned();
        let read_only = v["annotations"]["readOnlyHint"].as_bool() == Some(true);
        let mut schema = v.get("inputSchema").cloned().unwrap_or_else(|| json!({}));
        if !schema.is_object() {
            schema = json!({});
        }
        if schema.get("type").is_none() {
            schema["type"] = json!("object");
        }
        if schema.get("properties").is_none() && schema["type"] == "object" {
            schema["properties"] = json!({});
        }
        Some(Self {
            name,
            description: v
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            input_schema: schema,
            read_only,
        })
    }
}

/// The tool a Bot calls: `name` is `mcp__<server>__<tool>`.
pub(crate) struct McpTool {
    pub name: String,
    pub description: String,
    pub remote: Remote,
    pub slot: Arc<Slot>,
}

impl McpTool {
    pub(crate) fn new(name: String, remote: Remote, slot: Arc<Slot>) -> Self {
        let description = words::via(&remote.description, &slot.row.name);
        Self {
            name,
            description,
            remote,
            slot,
        }
    }
}

impl Tool for McpTool {
    fn name(&self) -> &str {
        &self.name
    }

    fn description(&self) -> &str {
        &self.description
    }

    fn schema(&self) -> Value {
        self.remote.input_schema.clone()
    }

    fn kind(&self) -> Option<&'static str> {
        Some(if self.remote.read_only { "read" } else { "run" })
    }

    fn run(&self, args: Value, mut ctx: ToolContext) -> BoxFuture<'_, ToolOutput> {
        Box::pin(async move {
            let db = ctx.db.clone();
            let call = self.slot.call(&db, &self.remote.name, args);
            let result = tokio::select! {
                r = call => r,
                () = ctx.cancelled() => return ToolOutput::error("stopped"),
            };
            match result {
                Ok(v) => to_output(&v, &ctx).await,
                Err(e) => ToolOutput::error(e.to_string()),
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tool_is_read_from_a_list_entry() {
        let v = json!({"name": "echo", "description": "say it", "annotations": {"readOnlyHint": true},
            "inputSchema": {"type": "object", "properties": {"text": {"type": "string"}}}});
        let r = Remote::from_json(&v).unwrap();
        assert!(r.read_only && r.description == "say it");
        assert_eq!(r.input_schema["properties"]["text"]["type"], "string");
        assert!(Remote::from_json(&json!({"description": "x"})).is_none());
    }

    #[test]
    fn a_missing_or_odd_schema_becomes_an_empty_object_schema() {
        let r = Remote::from_json(&json!({"name": "t", "inputSchema": 3})).unwrap();
        assert_eq!(r.input_schema, json!({"type": "object", "properties": {}}));
        assert!(!r.read_only);
    }
}
