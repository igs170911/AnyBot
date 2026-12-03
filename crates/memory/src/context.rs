//! What memory adds to the prompt (FR-mem-17, 18, 19; section ④ of FR-loop-1): the pinned notes and the ones for all Bots every turn, and up to five chunks found for each message.

use std::collections::HashSet;
use std::sync::Arc;

use anybot_store::Db;
use anybot_tools::{BoxFuture, PromptContext, utc_text};

use crate::search::{Ask, search};
use crate::words;

/// Most chunks brought with one message.
pub const PER_MESSAGE: usize = 5;

const DAY_MS: i64 = 86_400_000;

/// The memory part of a Bot's prompt; the skill list is answered by `inner`.
pub struct MemoryContext {
    db: Db,
    inner: Arc<dyn PromptContext>,
}

impl MemoryContext {
    /// Memory in `db` next to what `inner` adds (the skills).
    pub fn new(db: Db, inner: Arc<dyn PromptContext>) -> Self {
        Self { db, inner }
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

/// Up to [`PER_MESSAGE`] chunks found for `text`, with how long ago each was written; empty when nothing is near enough.
pub async fn found_text(db: &Db, bot: i64, text: &str, now_ms: i64) -> String {
    let always: HashSet<i64> = db
        .memory_always(bot)
        .await
        .unwrap_or_default()
        .iter()
        .map(|n| n.id)
        .collect();
    let ask = Ask {
        bot: Some(bot),
        limit: PER_MESSAGE + always.len(),
        now_ms,
    };
    let Ok(mut found) = search(db, text, ask).await else {
        return String::new();
    };
    found.retain(|f| !always.contains(&f.hit.chunk.note_id));
    found.truncate(PER_MESSAGE);
    let lines: Vec<String> = found
        .iter()
        .map(|f| {
            let h = &f.hit;
            let when = utc_text(h.updated_ms / 1000);
            words::chunk_line(
                h.chunk.note_id,
                &h.title,
                h.chunk.id,
                &when[..10],
                &words::age((now_ms - h.updated_ms) / DAY_MS),
                h.chunk.stale,
                &h.chunk.body,
            )
        })
        .collect();
    let notes: Vec<i64> = found.iter().map(|f| f.hit.chunk.note_id).collect();
    let _ = db.memory_touch(notes).await;
    lines.join("\n\n")
}

impl PromptContext for MemoryContext {
    fn skills_index(&self, bot: i64) -> BoxFuture<'_, String> {
        self.inner.skills_index(bot)
    }

    fn memory_pinned(&self, bot: i64) -> BoxFuture<'_, String> {
        Box::pin(async move { pinned_text(&self.db, bot).await })
    }

    fn memory_for_message(&self, bot: i64, text: &str) -> BoxFuture<'_, String> {
        let text = text.to_owned();
        Box::pin(async move { found_text(&self.db, bot, &text, crate::now_ms()).await })
    }
}

#[cfg(test)]
#[path = "context_tests.rs"]
mod tests;
