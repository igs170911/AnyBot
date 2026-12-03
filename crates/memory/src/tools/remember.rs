//! `remember`: write a fact into a note, made if there is none; a text much like one already there is reported first (FR-mem-22).

use std::collections::HashSet;

use anybot_store::MemNote;
use anybot_tools::{BoxFuture, ToolContext, ToolOutput};
use serde_json::{Value, json};

use super::{Memory, author, mine, object, origin, text_arg};
use crate::notes::{Edit, KINDS, NoteWrite, edit_chunk, save};
use crate::{text, words};

/// Share of terms two texts have in common above which they say the same.
pub(crate) const SAME: f64 = 0.6;
const MAX_CHARS: usize = 8000;

pub(super) fn schema() -> Value {
    object(
        &json!({
            "title": { "type": "string", "description": "title of the note (a person, a project, a topic)" },
            "content": { "type": "string", "description": "what to remember, Markdown; [[Title]] links to another note" },
            "kind": { "type": "string", "enum": KINDS, "description": "kind of a new note (default topic)" },
            "mode": { "type": "string", "enum": ["replace", "add"], "description": "when the content is much like a section already there: replace it, or add it besides" },
        }),
        &["title", "content"],
    )
}

pub(super) fn run(mem: Memory, args: Value, ctx: ToolContext) -> BoxFuture<'static, ToolOutput> {
    Box::pin(async move {
        match remember(&mem, &args, &ctx).await {
            Ok(t) => ToolOutput::ok(t),
            Err(e) => ToolOutput::error(e),
        }
    })
}

/// How alike two texts are: terms in common over all terms (0 to 1).
pub(crate) fn similarity(a: &str, b: &str) -> f64 {
    let a: HashSet<String> = text::terms(a).into_iter().collect();
    let b: HashSet<String> = text::terms(b).into_iter().collect();
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let both = a.intersection(&b).count() as f64;
    both / a.union(&b).count() as f64
}

/// A new note for this Bot.
async fn create(
    ctx: &ToolContext,
    title: &str,
    content: &str,
    kind: Option<String>,
    from: Option<anybot_store::Origin>,
) -> Result<String, String> {
    let n = save(
        &ctx.db,
        NoteWrite {
            title: Some(title.to_owned()),
            kind,
            owner_bot: Some(ctx.bot_id),
            body: content.to_owned(),
            made_by: "bot".into(),
            author: author(ctx),
            from,
            ..NoteWrite::default()
        },
    )
    .await
    .map_err(|e| e.to_string())?;
    Ok(words::saved(
        n.id,
        &n.title,
        usize::try_from(n.chunks).unwrap_or(0),
        true,
    ))
}

async fn remember(mem: &Memory, args: &Value, ctx: &ToolContext) -> Result<String, String> {
    let title = text_arg(args, "title").ok_or_else(|| words::need("title"))?;
    let content = text_arg(args, "content").ok_or_else(|| words::need("content"))?;
    if content.chars().count() > MAX_CHARS {
        return Err(words::too_long());
    }
    if mem.has_secret(&ctx.db, content).await || mem.has_secret(&ctx.db, title).await {
        return Err(words::secret_refused());
    }
    let kind = text_arg(args, "kind").map(str::to_owned);
    let existing = ctx
        .db
        .memory_find(title, Some(ctx.bot_id))
        .await
        .map_err(|e| e.to_string())?;
    let from = origin(ctx).await;
    let Some(note) = existing.filter(|n| mine(n, ctx.bot_id)) else {
        return create(ctx, title, content, kind, from).await;
    };
    let similar = most_similar(&ctx.db, &note, content).await?;
    let mode = text_arg(args, "mode");
    if let Some((c, _)) = &similar
        && mode.is_none()
    {
        return Ok(words::similar_found(note.id, &note.title, c.id, &c.body));
    }
    let n = match (mode, similar) {
        (Some("replace"), Some((c, _))) => {
            edit_chunk(
                &ctx.db,
                c.id,
                Edit::Replace(content.to_owned()),
                &author(ctx),
                from,
            )
            .await
        }
        _ => {
            let body = format!("{}\n\n{content}", note.body.trim_end());
            save(
                &ctx.db,
                NoteWrite {
                    note_id: Some(note.id),
                    kind,
                    body,
                    author: author(ctx),
                    from,
                    ..NoteWrite::default()
                },
            )
            .await
        }
    }
    .map_err(|e| e.to_string())?;
    Ok(words::saved(
        n.id,
        &n.title,
        usize::try_from(n.chunks).unwrap_or(0),
        false,
    ))
}

/// The live chunk of `note` that says nearly what `content` says.
async fn most_similar(
    db: &anybot_store::Db,
    note: &MemNote,
    content: &str,
) -> Result<Option<(anybot_store::MemChunk, f64)>, String> {
    let chunks = db.memory_chunks(note.id).await.map_err(|e| e.to_string())?;
    Ok(chunks
        .into_iter()
        .filter(|c| !c.stale)
        .map(|c| {
            let s = similarity(&c.body, content);
            (c, s)
        })
        .filter(|(_, s)| *s >= SAME)
        .max_by(|a, b| a.1.total_cmp(&b.1)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn similarity_is_terms_in_common_over_all_terms() {
        assert!((similarity("電話 0988", "電話 0988") - 1.0).abs() < 1e-9);
        assert!(similarity("電話 0988-111-222", "電話 0912-333-444") < SAME);
        assert!(similarity("他每天早上喝烏龍茶", "他每天早上喝烏龍茶。") >= SAME);
        assert!(similarity("", "x").abs() < 1e-9);
    }

    #[test]
    fn a_title_and_content_are_needed() {
        let s = schema();
        assert_eq!(s["required"], json!(["title", "content"]));
    }
}
