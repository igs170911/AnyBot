//! `recall`: look in memory, the same search that fills the prompt, up to 12 chunks (FR-mem-21).

use anybot_store::TaskFilter;
use anybot_tools::{BoxFuture, ToolContext, ToolOutput};
use serde_json::{Value, json};

use super::{Memory, now_ms, object, text_arg};
use crate::search::{Ask, search};
use crate::words;

const LIMIT: usize = 12;
const DAY_MS: i64 = 86_400_000;
const CONVERSATION_TASKS: u32 = 5;

pub(super) fn schema() -> Value {
    object(
        &json!({
            "query": { "type": "string", "description": "what to look for" },
            "scope": { "type": "string", "enum": ["bot", "all"], "description": "bot: this Bot's notes only; all: the shared ones only" },
            "conversation": { "type": "boolean", "description": "also look in the raw conversations" },
        }),
        &["query"],
    )
}

pub(super) fn run(mem: Memory, args: Value, ctx: ToolContext) -> BoxFuture<'static, ToolOutput> {
    Box::pin(async move {
        match recall(&mem, &args, &ctx).await {
            Ok(t) => ToolOutput::ok(t),
            Err(e) => ToolOutput::error(e),
        }
    })
}

async fn recall(mem: &Memory, args: &Value, ctx: &ToolContext) -> Result<String, String> {
    let query = text_arg(args, "query").ok_or_else(|| words::need("query"))?;
    let now = now_ms();
    let ask = Ask {
        bot: Some(ctx.bot_id),
        limit: LIMIT,
        now_ms: now,
    };
    let mut found = search(&ctx.db, mem.meaning(), query, ask)
        .await
        .map_err(|e| e.to_string())?;
    if let Some(scope) = text_arg(args, "scope") {
        found.retain(|f| f.hit.scope == scope);
    }
    let ids: Vec<i64> = found.iter().map(|f| f.hit.chunk.id).collect();
    let sources = ctx
        .db
        .memory_sources(ids)
        .await
        .map_err(|e| e.to_string())?;
    let zone = anybot_tools::zone(&ctx.db).await;
    let mut out = Vec::new();
    for f in &found {
        let h = &f.hit;
        let age = words::age((now - h.updated_ms) / DAY_MS);
        let mut line = words::chunk_line(
            h.chunk.note_id,
            &h.title,
            h.chunk.id,
            &zone.date(h.updated_ms),
            &age,
            h.chunk.stale,
            &h.chunk.body,
        );
        let seqs: Vec<i64> = sources
            .iter()
            .filter(|s| s.chunk_id == h.chunk.id)
            .map(|s| s.message_seq)
            .collect();
        if !seqs.is_empty() {
            line.push('\n');
            line.push_str(&words::sources_line(&seqs));
        }
        out.push(line);
    }
    let notes: Vec<i64> = found.iter().map(|f| f.hit.chunk.note_id).collect();
    ctx.db
        .memory_touch(notes)
        .await
        .map_err(|e| e.to_string())?;
    if args.get("conversation").and_then(Value::as_bool) == Some(true) {
        out.extend(conversation(query, ctx).await?);
    }
    if out.is_empty() {
        return Ok(words::NOTHING_FOUND.to_owned());
    }
    Ok(out.join("\n\n"))
}

/// The tasks of this Bot whose request mentions `query` (the log `activity_search` reads).
async fn conversation(query: &str, ctx: &ToolContext) -> Result<Vec<String>, String> {
    let filter = TaskFilter {
        bot_id: Some(ctx.bot_id),
        query: Some(query.to_owned()),
        ..TaskFilter::default()
    };
    let rows = ctx
        .db
        .list_tasks(filter, CONVERSATION_TASKS)
        .await
        .map_err(|e| e.to_string())?;
    if rows.is_empty() {
        return Ok(Vec::new());
    }
    let zone = anybot_tools::zone(&ctx.db).await;
    let mut out = vec![words::conversation_header().to_owned()];
    out.extend(
        rows.iter()
            .map(|r| words::task_line(r.id, &zone.minute(r.started_ms), &r.text)),
    );
    Ok(vec![out.join("\n")])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_query_is_needed_and_scope_is_bot_or_all() {
        let s = schema();
        assert_eq!(s["required"], json!(["query"]));
        assert_eq!(s["properties"]["scope"]["enum"], json!(["bot", "all"]));
    }
}
