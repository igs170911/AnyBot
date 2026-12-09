//! One tool of an MCP server as a [`Tool`] a Bot can call.

use std::sync::Arc;

use anybot_tools::{BoxFuture, Tool, ToolContext, ToolOutput};
use serde_json::{Value, json};

use crate::app::{self, Origin, UiMeta, ui_meta};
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
    /// Its screen and who may call it (`_meta.ui`).
    pub ui: UiMeta,
    /// The entry as the server sent it (a screen is told which tool it shows).
    pub def: Value,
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
            ui: ui_meta(v),
            def: v.clone(),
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
            let call = self.slot.call(&db, &self.remote.name, args.clone());
            let result = tokio::select! {
                r = call => r,
                () = ctx.cancelled() => return ToolOutput::error("stopped"),
            };
            let Some(uri) = self.remote.ui.resource_uri.as_deref() else {
                return match result {
                    Ok(v) => to_output(&v, &ctx, true).await,
                    Err(e) => ToolOutput::error(e.to_string()),
                };
            };
            let origin = Origin {
                server_id: self.slot.row.id,
                server: &self.slot.row.name,
                tool: &self.remote.name,
                resource_uri: uri,
            };
            match result {
                // a tool with a screen: `structuredContent` is for the screen, the model gets the content
                Ok(v) => {
                    let mut out = to_output(&v, &ctx, false).await;
                    let picture = out.detail.take();
                    let detail = app::detail(&origin, &args, Some(&v), picture);
                    out.with_detail(detail)
                }
                Err(e) => {
                    let detail = app::detail(&origin, &args, None, None);
                    ToolOutput::error(e.to_string()).with_detail(detail)
                }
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
