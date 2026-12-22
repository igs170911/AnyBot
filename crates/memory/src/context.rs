//! What memory adds to the prompt (FR-mem-17, 18, 19; section ④ of FR-loop-1): the pinned notes and the ones for all Bots every turn, and up to five chunks found for each message.

use std::collections::HashSet;
use std::sync::Arc;

use anybot_store::Db;
use anybot_tools::{BoxFuture, Carried, Piece, PromptContext};
use serde_json::json;

use crate::relevant::about;
use crate::search::{Ask, MIN_SCORE, search_all};
use crate::semantic::Semantic;
use crate::words;

/// Most chunks brought with one message.
pub const PER_MESSAGE: usize = 5;

const DAY_MS: i64 = 86_400_000;

/// The memory part of a Bot's prompt; the skill list is answered by `inner`.
pub struct MemoryContext {
    db: Db,
    inner: Arc<dyn PromptContext>,
    meaning: Option<Arc<Semantic>>,
}

impl MemoryContext {
    /// Memory in `db` next to what `inner` adds (the skills).
    pub fn new(db: Db, inner: Arc<dyn PromptContext>) -> Self {
        Self {
            db,
            inner,
            meaning: None,
        }
    }

    /// Find chunks by meaning too (FR-mem-14, 18).
    #[must_use]
    pub fn with_meaning(mut self, meaning: Arc<Semantic>) -> Self {
        self.meaning = Some(meaning);
        self
    }
}

/// The notes that are in the prompt every turn, as the model reads them. The
/// text has no ages in it: it must be the same from turn to turn so the prompt
/// can be cached, and it changes only when a note does.
pub async fn pinned_text(db: &Db, bot: i64) -> String {
    let notes = db.memory_always(bot).await.unwrap_or_default();
    notes
        .iter()
        .map(|n| format!("〔{}〕\n{}", n.title, n.body.trim()))
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// Longest piece of a chunk kept in the record the chat shows, in characters.
const SHOWN: usize = 160;

/// Up to [`PER_MESSAGE`] chunks found for `text`: the pieces for the prompt (with how long ago each was written) and a record of each with why it was found; empty when nothing is near enough.
pub async fn found_text(
    db: &Db,
    meaning: Option<&Semantic>,
    bot: i64,
    text: &str,
    now_ms: i64,
) -> Carried {
    let always: HashSet<i64> = db
        .memory_always(bot)
        .await
        .unwrap_or_default()
        .iter()
        .map(|n| n.id)
        .collect();
    let ask = Ask {
        bot: Some(bot),
        limit: PER_MESSAGE,
        now_ms,
    };
    let Ok(found) = search_all(db, meaning, text, ask).await else {
        return Carried::default();
    };
    let floor = meaning.and_then(|m| m.embedder().unrelated_below());
    let mut found = about(text, found, floor);
    found.retain(|f| f.score >= MIN_SCORE && !always.contains(&f.hit.chunk.note_id));
    found.truncate(PER_MESSAGE);
    let zone = anybot_tools::zone(db).await;
    let pieces = found
        .iter()
        .map(|f| {
            let h = &f.hit;
            Piece {
                id: format!("{}:{}:{}", h.chunk.id, h.chunk.stale, h.title),
                head: words::chunk_head(
                    h.chunk.note_id,
                    &h.title,
                    h.chunk.id,
                    &zone.date(h.updated_ms),
                    &words::age((now_ms - h.updated_ms) / DAY_MS),
                    h.chunk.stale,
                ),
                body: h.chunk.body.clone(),
            }
        })
        .collect();
    let items = found
        .iter()
        .enumerate()
        .map(|(i, f)| {
            let c = &f.hit.chunk;
            json!({
                "note_id": c.note_id, "title": f.hit.title, "chunk_id": c.id,
                "heading": c.heading, "text": c.body.chars().take(SHOWN).collect::<String>(),
                "place": i + 1, "score": (f.score * 100.0).round() / 100.0,
                "text_rank": f.why.text_rank, "coverage": (f.why.coverage * 100.0).round() / 100.0,
                "vec_rank": f.why.vec_rank, "similarity": (f.why.similarity * 100.0).round() / 100.0,
                "via": f.why.via, "pinned": f.why.pinned, "recent": f.why.recent,
                "stale": f.why.stale,
            })
        })
        .collect();
    let notes: Vec<i64> = found.iter().map(|f| f.hit.chunk.note_id).collect();
    let _ = db.memory_touch(notes).await;
    Carried { pieces, items }
}

impl PromptContext for MemoryContext {
    fn skills_index(&self, bot: i64) -> BoxFuture<'_, String> {
        self.inner.skills_index(bot)
    }

    fn memory_pinned(&self, bot: i64) -> BoxFuture<'_, String> {
        Box::pin(async move { pinned_text(&self.db, bot).await })
    }

    fn memory_for_message(&self, bot: i64, text: &str) -> BoxFuture<'_, Carried> {
        let text = text.to_owned();
        Box::pin(async move {
            found_text(
                &self.db,
                self.meaning.as_deref(),
                bot,
                &text,
                crate::now_ms(),
            )
            .await
        })
    }
}

#[cfg(test)]
#[path = "context_tests.rs"]
mod tests;
