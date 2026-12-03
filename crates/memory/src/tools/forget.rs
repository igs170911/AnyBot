//! `forget`: drop a note into 「最近刪除」 or take one chunk out of it; only by number (FR-mem-24).

use anybot_tools::{BoxFuture, ToolContext, ToolOutput};
use serde_json::{Value, json};

use super::{Memory, author, mine, object, origin};
use crate::notes::{Edit, edit_chunk};
use crate::words;

pub(super) fn schema() -> Value {
    object(
        &json!({
            "note_id": { "type": "integer", "description": "number of the note to forget whole" },
            "chunk_id": { "type": "integer", "description": "number of one section to forget" },
        }),
        &[],
    )
}

pub(super) fn run(_mem: Memory, args: Value, ctx: ToolContext) -> BoxFuture<'static, ToolOutput> {
    Box::pin(async move {
        match forget(&args, &ctx).await {
            Ok(t) => ToolOutput::ok(t),
            Err(e) => ToolOutput::error(e),
        }
    })
}

async fn forget(args: &Value, ctx: &ToolContext) -> Result<String, String> {
    let note_id = args.get("note_id").and_then(Value::as_i64);
    let chunk_id = args.get("chunk_id").and_then(Value::as_i64);
    match (note_id, chunk_id) {
        (Some(id), None) => {
            let note = ctx.db.memory_note(id).await.map_err(|e| e.to_string())?;
            let Some(note) = note.filter(|n| mine(n, ctx.bot_id)) else {
                return Err(words::no_such_note(id));
            };
            ctx.db.memory_delete(id).await.map_err(|e| e.to_string())?;
            Ok(words::forgot_note(id, &note.title))
        }
        (None, Some(id)) => {
            let chunk = ctx.db.memory_chunk(id).await.map_err(|e| e.to_string())?;
            let note = match &chunk {
                Some(c) => ctx
                    .db
                    .memory_note(c.note_id)
                    .await
                    .map_err(|e| e.to_string())?,
                None => None,
            };
            if !note.is_some_and(|n| mine(&n, ctx.bot_id)) {
                return Err(words::no_such_chunk(id));
            }
            let from = origin(ctx).await;
            edit_chunk(&ctx.db, id, Edit::Remove, &author(ctx), from)
                .await
                .map_err(|e| e.to_string())?;
            Ok(words::forgot_chunk(id))
        }
        _ => Err(words::need("note_id / chunk_id")),
    }
}
