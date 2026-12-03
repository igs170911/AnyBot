//! Tidying suggestions (FR-mem-34): notes that look like each other, notes nobody has used for half a year, the token cost of the pinned ones, and merging two notes when the user says so.

use std::collections::HashSet;

use anybot_store::{Db, MemFilter, MemNote};

use crate::notes::{self, NoteWrite, Result};
use crate::text;

/// Half a year, in milliseconds.
pub const IDLE_MS: i64 = 182 * 24 * 3600 * 1000;

/// How alike (0 to 1) two notes' words must be to suggest merging them.
const ALIKE: f64 = 0.6;

/// Most notes compared with each other (the pairs grow with the square).
const MAX_COMPARED: usize = 300;

/// What the user may tidy.
#[derive(Debug, Clone, Default)]
pub struct Suggestions {
    /// Pairs that look alike: the older one first.
    pub similar: Vec<(MemNote, MemNote)>,
    /// Not pinned, not used or changed for half a year.
    pub idle: Vec<MemNote>,
}

/// A rough count of the tokens of a text: a Chinese character is about one, other text four characters one.
pub fn tokens(text: &str) -> usize {
    let wide = text.chars().filter(|c| *c as u32 >= 0x2E80).count();
    let other = text.chars().count() - wide;
    wide + other.div_ceil(4)
}

/// The most tokens the pinned notes cost one Bot each turn: the shared ones plus that Bot's own, the largest Bot.
/// `scope` and `bot` cut it down the way the notes list is cut.
pub async fn pinned_tokens(db: &Db, scope: Option<String>, bot: Option<i64>) -> Result<usize> {
    let pinned = db
        .memory_list(MemFilter {
            pinned: Some(true),
            scope,
            bot,
            ..MemFilter::default()
        })
        .await?;
    let cost = |n: &MemNote| tokens(&n.title) + tokens(&n.body);
    let shared: usize = pinned.iter().filter(|n| n.scope == "all").map(cost).sum();
    let mut own: std::collections::HashMap<i64, usize> = std::collections::HashMap::new();
    for n in pinned.iter().filter(|n| n.scope != "all") {
        *own.entry(n.owner_bot.unwrap_or(0)).or_default() += cost(n);
    }
    Ok(shared + own.values().copied().max().unwrap_or(0))
}

fn words(n: &MemNote) -> HashSet<String> {
    text::terms(&format!("{} {}", n.title, n.body))
        .into_iter()
        .collect()
}

fn alike(a: &HashSet<String>, b: &HashSet<String>) -> f64 {
    let both = a.intersection(b).count();
    let any = a.len() + b.len() - both;
    if any == 0 {
        0.0
    } else {
        both as f64 / any as f64
    }
}

/// Remember that the user wants both notes of a pair kept: the pair is not suggested again.
pub async fn keep_both(db: &Db, a: i64, b: i64) -> Result<()> {
    db.memory_keep_pair(a, b).await?;
    Ok(())
}

/// Find what is worth tidying; nothing is changed.
/// `scope` and `bot` cut the notes looked at the way the notes list is cut.
pub async fn suggest(
    db: &Db,
    now_ms: i64,
    scope: Option<String>,
    bot: Option<i64>,
) -> Result<Suggestions> {
    let mut all = db
        .memory_list(MemFilter {
            scope,
            bot,
            ..MemFilter::default()
        })
        .await?;
    all.retain(|n| n.kind != "journal");
    all.sort_by_key(|n| n.id);
    all.truncate(MAX_COMPARED);
    let sets: Vec<HashSet<String>> = all.iter().map(words).collect();
    let kept: HashSet<(i64, i64)> = db.memory_kept_pairs().await?.into_iter().collect();
    let mut out = Suggestions::default();
    for i in 0..all.len() {
        for j in i + 1..all.len() {
            let (a, b) = (&all[i], &all[j]);
            let same_reach = a.scope == b.scope && (a.scope == "all" || a.owner_bot == b.owner_bot);
            if same_reach && !kept.contains(&(a.id, b.id)) && alike(&sets[i], &sets[j]) >= ALIKE {
                out.similar.push((a.clone(), b.clone()));
            }
        }
    }
    out.idle = all
        .into_iter()
        .filter(|n| !n.pinned && now_ms - n.used_ms.unwrap_or(0).max(n.updated_ms) > IDLE_MS)
        .collect();
    Ok(out)
}

/// Fold `drop` into `keep`: its text goes under the text of `keep` (unless that already holds it) and it goes to 「最近刪除」.
pub async fn merge(db: &Db, keep: i64, drop: i64, author: &str) -> Result<MemNote> {
    let a = db
        .memory_note(keep)
        .await?
        .ok_or(notes::Error::NoNote(keep))?;
    let b = db
        .memory_note(drop)
        .await?
        .ok_or(notes::Error::NoNote(drop))?;
    let body = if a.body.contains(b.body.trim()) {
        a.body.clone()
    } else {
        format!("{}\n\n{}", a.body.trim_end(), b.body.trim())
    };
    let saved = notes::save(
        db,
        NoteWrite {
            note_id: Some(keep),
            body,
            made_by: a.by,
            author: author.to_owned(),
            ..NoteWrite::default()
        },
    )
    .await?;
    db.memory_delete(drop).await?;
    Ok(saved)
}

#[cfg(test)]
#[path = "suggest_tests.rs"]
mod tests;
