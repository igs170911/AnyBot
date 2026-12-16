//! `read_result`: re-reads a tool result that was collapsed in the chat.

use serde_json::{Value, json};

use anybot_tools::{BoxFuture, Tool, ToolContext, ToolOutput};

pub(crate) struct ReadResult;

impl Tool for ReadResult {
    fn name(&self) -> &str {
        "read_result"
    }
    fn kind(&self) -> Option<&'static str> {
        Some("read")
    }
    fn description(&self) -> &str {
        super::words::READ_RESULT_DESC
    }
    fn notes(&self) -> &[anybot_tools::Note] {
        super::words::READ_RESULT_NOTES
    }
    fn schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "id": { "type": "integer", "description": super::words::READ_RESULT_ID },
                "offset": { "type": "integer", "description": "first character to read, for long output" },
            },
            "required": ["id"],
        })
    }
    fn run(&self, args: Value, ctx: ToolContext) -> BoxFuture<'_, ToolOutput> {
        Box::pin(async move {
            let Some(id) = args["id"].as_u64() else {
                return ToolOutput::error(super::words::READ_RESULT_BAD_ID);
            };
            let offset = args["offset"]
                .as_u64()
                .map_or(0, |n| usize::try_from(n).unwrap_or(0));
            if let Some(t) = super::read_stored(&ctx.db, id, offset) {
                return ToolOutput::ok(t);
            }
            if id >= super::output::BLOB_ID_BASE {
                return ToolOutput::error(super::words::result_expired(id));
            }
            let text = stored_text(&ctx, id).await;
            match text {
                Some(t) => ToolOutput::ok(t),
                None => ToolOutput::error(super::words::result_not_found(id)),
            }
        })
    }
}

/// The text stored under event `id` of this thread: a tool result, or the
/// words of an answer (a figure shrunk in the history is read back by its seq).
async fn stored_text(ctx: &ToolContext, id: u64) -> Option<String> {
    for (kind, keys) in [
        ("tool.finished", &["text"][..]),
        ("text.done", &["final", "text"][..]),
        ("step.model", &["text"][..]),
    ] {
        let events = ctx
            .db
            .thread_events_of_kind(ctx.thread_id, kind, id, id)
            .await
            .ok()?;
        let Some(e) = events.into_iter().next() else {
            continue;
        };
        let b: Value = serde_json::from_str(&e.data.body).ok()?;
        if let Some(t) = keys.iter().find_map(|k| b.get(*k)?.as_str()) {
            return Some(t.to_owned());
        }
    }
    None
}
