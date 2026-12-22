//! The notes a Bot has with it every turn (FR-mem-17): the pinned ones and the ones for all Bots, as many as fit [`BUDGET`]; the rest is found by search like any other note.

use std::collections::HashSet;

use anybot_store::{Db, MemNote};

use crate::suggest::tokens;
use crate::words;

/// The most tokens these notes take of every turn, the same number the memory page shows.
pub const BUDGET: usize = 2_000;

/// The notes one Bot would always have, split by what fits.
#[derive(Debug, Clone, Default)]
pub struct Always {
    /// In the prompt every turn, the last changed first.
    pub told: Vec<MemNote>,
    /// Too much: only searched for, the last changed first.
    pub left: Vec<MemNote>,
}

/// A note as the model reads it every turn.
fn told(n: &MemNote) -> String {
    format!("〔{}〕\n{}", n.title, n.body.trim())
}

fn cost(n: &MemNote) -> usize {
    tokens(&told(n))
}

/// Split `notes` (the last changed first) by what fits: the pinned ones have the first pick, as
/// the pin is how the person says which matter; a note is never cut in two.
fn split(notes: Vec<MemNote>) -> Always {
    let mut used = 0;
    let mut fits = HashSet::new();
    for pinned in [true, false] {
        for n in notes.iter().filter(|n| n.pinned == pinned) {
            let c = cost(n);
            if used + c <= BUDGET {
                used += c;
                fits.insert(n.id);
            }
        }
    }
    let (told, left) = notes.into_iter().partition(|n| fits.contains(&n.id));
    Always { told, left }
}

impl Always {
    /// What `bot` has with it every turn; for bot 0, only what all Bots share.
    pub async fn of(db: &Db, bot: i64) -> Self {
        split(db.memory_always(bot).await.unwrap_or_default())
    }

    /// The text for the prompt. It has no ages in it and changes only when a note does, so the
    /// prompt can be cached.
    pub fn text(&self) -> String {
        let mut parts: Vec<String> = self.told.iter().map(told).collect();
        if !self.left.is_empty() {
            let titles: Vec<&str> = self.left.iter().map(|n| n.title.as_str()).collect();
            parts.push(words::always_left(&titles));
        }
        parts.join("\n\n")
    }

    /// The tokens all of them would take, the ones that do not fit too.
    pub fn wanted(&self) -> usize {
        self.told.iter().chain(&self.left).map(cost).sum()
    }
}

/// The notes that do not fit for `bot`, or, with none given, for any of the Bots.
pub async fn left_out(db: &Db, bot: Option<i64>) -> HashSet<i64> {
    let bots = match bot {
        Some(b) => vec![b],
        None => db
            .list_bots(false)
            .await
            .map_or_else(|_| vec![0], |all| all.iter().map(|b| b.id).collect()),
    };
    let mut out = HashSet::new();
    for b in bots {
        out.extend(Always::of(db, b).await.left.iter().map(|n| n.id));
    }
    out
}

#[cfg(test)]
#[path = "always_tests.rs"]
mod tests;
