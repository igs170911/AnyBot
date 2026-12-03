//! Finding chunks (FR-mem-14, 15): full-text top 30, one more step along the links, weights, the best few above a score.
//!
//! The ranking is a fusion of ranked lists (`fuse`), so the vector path of M6 is one more list.

use std::collections::HashMap;

use anybot_store::{ChunkHit, Db};

use crate::notes::Result;
use crate::text;

/// Chunks each path hands to the fusion.
const PER_PATH: usize = 30;
/// The constant of reciprocal rank fusion.
const RRF_K: f64 = 60.0;
/// Chunks of a linked note that come along.
const PER_LINKED: i64 = 2;
/// How many of the best chunks lead along their note's links.
const LEADING: usize = 5;
/// A chunk of a linked note scores this much of the chunk that led to it.
const LINK_FACTOR: f64 = 0.5;
const PIN_BONUS: f64 = 0.15;
const RECENT_BONUS: f64 = 0.1;
const RECENT_DAYS: i64 = 30;
const STALE_FACTOR: f64 = 0.5;
/// Below this score a chunk is not worth bringing.
pub const MIN_SCORE: f64 = 0.2;
/// Share of the query terms a text hit must contain, and the fewest terms.
const MIN_COVERAGE: f64 = 0.2;
const MIN_TERMS: usize = 2;
const DAY_MS: i64 = 86_400_000;

/// Why a chunk was found (FR-mem-29).
#[derive(Debug, Clone, PartialEq)]
pub struct Why {
    /// Place in the full-text list (1 is best); `None` when it came along a link.
    pub text_rank: Option<usize>,
    /// Share of the query's terms the chunk holds (0 to 1).
    pub coverage: f64,
    /// Title of the note whose link led here.
    pub via: Option<String>,
    /// Pinned bonus applied.
    pub pinned: bool,
    /// Changed lately.
    pub recent: bool,
    /// Marked 「（以前）」, so scored lower.
    pub stale: bool,
}

/// A chunk with its score and the reasons.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    /// The chunk and its note's facts.
    pub hit: ChunkHit,
    /// Final score.
    pub score: f64,
    /// Place in the result (1 is best).
    pub place: usize,
    /// Reasons.
    pub why: Why,
}

/// What a search is asked for.
#[derive(Debug, Clone, Copy)]
pub struct Ask {
    /// The Bot asking (`None`: the person, sees every note).
    pub bot: Option<i64>,
    /// Most chunks to return.
    pub limit: usize,
    /// Now, in milliseconds (for what changed lately).
    pub now_ms: i64,
}

/// Fuse ranked lists of ids (best first) by reciprocal rank; scores are scaled so one list gives 1 to its first.
pub fn fuse(lists: &[Vec<i64>]) -> HashMap<i64, f64> {
    let mut score: HashMap<i64, f64> = HashMap::new();
    for list in lists {
        for (i, id) in list.iter().enumerate() {
            *score.entry(*id).or_default() += (RRF_K + 1.0) / (RRF_K + 1.0 + i as f64);
        }
    }
    score
}

fn coverage(query: &[String], hit: &ChunkHit) -> (usize, f64) {
    let have: std::collections::HashSet<String> = text::terms(&format!(
        "{} {} {}",
        hit.title, hit.chunk.heading, hit.chunk.body
    ))
    .into_iter()
    .collect();
    let n = query.iter().filter(|t| have.contains(*t)).count();
    (n, n as f64 / query.len().max(1) as f64)
}

fn weight(hit: &ChunkHit, base: f64, now_ms: i64) -> (f64, bool, bool) {
    let age = ((now_ms - hit.updated_ms) / DAY_MS).max(0);
    let recent = age < RECENT_DAYS;
    let mut s = base;
    if hit.pinned {
        s += PIN_BONUS;
    }
    if recent {
        s += RECENT_BONUS * (1.0 - age as f64 / RECENT_DAYS as f64);
    }
    if hit.chunk.stale {
        s *= STALE_FACTOR;
    }
    (s, hit.pinned, recent)
}

/// Search the notes for `query`: the best chunks, best first, each above [`MIN_SCORE`].
pub async fn search(db: &Db, query: &str, ask: Ask) -> Result<Vec<Found>> {
    let terms = text::query_terms(query);
    let Some(expr) = text::match_expr(&terms) else {
        return Ok(Vec::new());
    };
    let need = MIN_TERMS.min(terms.len());
    let mut hits: Vec<(ChunkHit, usize, f64)> = Vec::new();
    for h in db.memory_search_text(expr, ask.bot, PER_PATH).await? {
        let (n, cov) = coverage(&terms, &h);
        if n >= need && cov >= MIN_COVERAGE.min(1.0) {
            hits.push((h, n, cov));
        }
    }
    let text_list: Vec<i64> = hits.iter().map(|(h, ..)| h.chunk.id).collect();
    let base = fuse(&[text_list]);
    let mut found: Vec<Found> = Vec::new();
    for (i, (h, _, cov)) in hits.iter().enumerate() {
        let (score, pinned, recent) = weight(h, base[&h.chunk.id], ask.now_ms);
        found.push(Found {
            score,
            place: 0,
            why: Why {
                text_rank: Some(i + 1),
                coverage: *cov,
                via: None,
                pinned,
                recent,
                stale: h.chunk.stale,
            },
            hit: h.clone(),
        });
    }
    // one more step along the links, from the best chunks
    let leaders: Vec<&Found> = found.iter().take(LEADING).collect();
    let mut notes: Vec<i64> = leaders.iter().map(|f| f.hit.chunk.note_id).collect();
    notes.dedup();
    let mut extra = Vec::new();
    for (from, h) in db.memory_linked_chunks(notes, ask.bot, PER_LINKED).await? {
        if found.iter().any(|f| f.hit.chunk.id == h.chunk.id)
            || extra.iter().any(|f: &Found| f.hit.chunk.id == h.chunk.id)
        {
            continue;
        }
        let Some(lead) = leaders.iter().find(|f| f.hit.chunk.note_id == from) else {
            continue;
        };
        let (score, pinned, recent) = weight(&h, lead.score.min(1.0) * LINK_FACTOR, ask.now_ms);
        extra.push(Found {
            score,
            place: 0,
            why: Why {
                text_rank: None,
                coverage: 0.0,
                via: Some(lead.hit.title.clone()),
                pinned,
                recent,
                stale: h.chunk.stale,
            },
            hit: h,
        });
    }
    found.extend(extra);
    found.retain(|f| f.score >= MIN_SCORE);
    found.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then(a.hit.chunk.id.cmp(&b.hit.chunk.id))
    });
    found.truncate(ask.limit);
    for (i, f) in found.iter_mut().enumerate() {
        f.place = i + 1;
    }
    Ok(found)
}

#[cfg(test)]
#[path = "search_tests.rs"]
mod tests;
