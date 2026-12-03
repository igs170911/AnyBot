//! `update_note`: rewrite one chunk, or mark it stale; what it said goes to the version history (FR-mem-23).

use anybot_tools::{BoxFuture, ToolContext, ToolOutput};
use serde_json::{Value, json};

use super::{Memory, author, mine, object, origin, text_arg};
use crate::notes::{Edit, edit_chunk};
use crate::words;

pub(super) fn schema() -> Value {
    object(
        &json!({
            "chunk_id": { "type": "integer", "description": "number of the section (from recall)" },
            "text": { "type": "string", "description": "the new text of the section" },
            "stale": { "type": "boolean", "description": "mark the section as no longer true" },
        }),
        &["chunk_id"],
    )
}

pub(super) fn run(mem: Memory, args: Value, ctx: ToolContext) -> BoxFuture<'static, ToolOutput> {
    Box::pin(async move {
        match update(&mem, &args, &ctx).await {
            Ok(t) => ToolOutput::ok(t),
            Err(e) => ToolOutput::error(e),
        }
    })
}

async fn update(mem: &Memory, args: &Value, ctx: &ToolContext) -> Result<String, String> {
    let id = args
        .get("chunk_id")
        .and_then(Value::as_i64)
        .ok_or_else(|| words::need("chunk_id"))?;
    let text = text_arg(args, "text");
    let stale = args.get("stale").and_then(Value::as_bool) == Some(true);
    if text.is_none() && !stale {
        return Err(words::need("text / stale"));
    }
    if let Some(t) = text
        && mem.has_secret(&ctx.db, t).await
    {
        return Err(words::secret_refused());
    }
    let chunk = ctx.db.memory_chunk(id).await.map_err(|e| e.to_string())?;
    let note = match &chunk {
        Some(c) => ctx
            .db
            .memory_note(c.note_id)
            .await
            .map_err(|e| e.to_string())?,
        None => None,
    };
    let (Some(_), Some(note)) = (chunk, note) else {
        return Err(words::no_such_chunk(id));
    };
    if !mine(&note, ctx.bot_id) {
        return Err(words::no_such_chunk(id));
    }
    let edit = match (text, stale) {
        (Some(t), true) => Edit::Supersede(t.to_owned()),
        (Some(t), false) => Edit::Replace(t.to_owned()),
        (None, _) => Edit::Stale,
    };
    let from = origin(ctx).await;
    let n = edit_chunk(&ctx.db, id, edit, &author(ctx), from)
        .await
        .map_err(|e| e.to_string())?;
    Ok(if text.is_none() {
        words::marked_stale(id)
    } else {
        words::updated(id, n.id)
    })
}
