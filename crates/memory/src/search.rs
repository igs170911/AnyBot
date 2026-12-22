//! Finding chunks (FR-mem-14, 15): full-text top 30 and, once the model is
//! ready, the 30 nearest in meaning; fused by rank, one more step along the
//! links, weights, the best few above a score.

use std::collections::HashMap;

use anybot_store::{ChunkHit, Db};

use crate::notes::Result;
use crate::semantic::Semantic;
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
pub const MIN_SCORE: f64 = 0.25;
/// Share of the query terms a text hit must contain, and the fewest terms.
const MIN_COVERAGE: f64 = 0.34;
const MIN_TERMS: usize = 2;
const DAY_MS: i64 = 86_400_000;
/// Chunks the meaning path looks at before keeping what the asker sees.
const VEC_LOOK: usize = 120;
/// Cosine at which a chunk found by meaning starts to count, and where it counts fully
/// (#66, bge-small-zh: unrelated questions reach about 0.45, right answers 0.50–0.75).
const VEC_FLOOR: f32 = 0.50;
const VEC_FULL: f32 = 0.70;

/// Why a chunk was found (FR-mem-29).
#[derive(Debug, Clone, PartialEq)]
pub struct Why {
    /// Place in the full-text list (1 is best); `None` when it came along a link.
    pub text_rank: Option<usize>,
    /// Share of the query's terms the chunk holds (0 to 1).
    pub coverage: f64,
    /// Place in the list by meaning (1 is best); `None` when not in it.
    pub vec_rank: Option<usize>,
    /// Cosine with the question (0 when not found by meaning).
    pub similarity: f64,
    /// Cosine with the question however far it is; `None` when the chunk has no vector (yet).
    pub cosine: Option<f64>,
    /// How many of the question's words the chunk holds.
    pub matched: usize,
    /// The score of the two lists fused, before links and weights.
    pub fused: f64,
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
            *score.entry(*id).or_default() += rrf(i);
        }
    }
    score
}

fn rrf(place: usize) -> f64 {
    (RRF_K + 1.0) / (RRF_K + 1.0 + place as f64)
}

/// How much a chunk found by meaning counts, from its cosine (0 to 1).
pub fn vec_weight(similarity: f32) -> f64 {
    f64::from(((similarity - VEC_FLOOR) / (VEC_FULL - VEC_FLOOR)).clamp(0.0, 1.0))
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

/// A chunk of the full-text list, how many of the query's terms it holds and their share.
type WordHit = (ChunkHit, usize, f64);
/// The meaning list with each chunk's cosine, then the cosine of the full-text hits that have one.
type Near = (Vec<(ChunkHit, f32)>, HashMap<i64, f32>);

/// The full-text list: hits holding enough of the query's terms, best first, with their coverage.
async fn by_words(db: &Db, query: &str, bot: Option<i64>) -> Result<Vec<WordHit>> {
    let terms = text::query_terms(query);
    let Some(expr) = text::match_expr(&terms) else {
        return Ok(Vec::new());
    };
    let need = MIN_TERMS.min(terms.len());
    let mut hits = Vec::new();
    for h in db.memory_search_text(expr, bot, PER_PATH).await? {
        let (n, cov) = coverage(&terms, &h);
        if n >= need && cov >= MIN_COVERAGE.min(1.0) {
            hits.push((h, n, cov));
        }
    }
    Ok(hits)
}

/// The meaning list: the nearest chunks the asker sees, best first, with their cosine.
async fn by_meaning(
    db: &Db,
    meaning: Option<&Semantic>,
    query: &str,
    bot: Option<i64>,
    words: &[WordHit],
) -> Result<Near> {
    let Some(sem) = meaning else {
        return Ok(Near::default());
    };
    let also: Vec<i64> = words.iter().map(|w| w.0.chunk.id).collect();
    let (near, cosines) = sem.find_with(query, VEC_LOOK, &also).await;
    if near.is_empty() {
        return Ok(Near::default());
    }
    let sims: HashMap<i64, f32> = near.iter().copied().collect();
    let mut hits = db
        .memory_chunk_hits(near.iter().map(|(id, _)| *id).collect(), bot)
        .await?;
    hits.truncate(PER_PATH);
    let hits = hits
        .into_iter()
        .map(|h| {
            let s = sims.get(&h.chunk.id).copied().unwrap_or(0.0);
            (h, s)
        })
        .collect();
    Ok((hits, cosines))
}

/// Both lists fused by rank (the meaning list counts by its cosine), each chunk once.
fn fused(words: &[WordHit], (meaning, cosines): &Near, now_ms: i64) -> Vec<Found> {
    let mut found: Vec<Found> = Vec::new();
    for (i, (h, n, cov)) in words.iter().enumerate() {
        found.push(Found {
            hit: h.clone(),
            score: rrf(i),
            place: 0,
            why: Why {
                text_rank: Some(i + 1),
                coverage: *cov,
                vec_rank: None,
                similarity: 0.0,
                cosine: cosines.get(&h.chunk.id).copied().map(f64::from),
                matched: *n,
                fused: 0.0,
                via: None,
                pinned: false,
                recent: false,
                stale: h.chunk.stale,
            },
        });
    }
    for (i, (h, sim)) in meaning.iter().enumerate() {
        let add = rrf(i) * vec_weight(*sim);
        if let Some(f) = found.iter_mut().find(|f| f.hit.chunk.id == h.chunk.id) {
            f.score += add;
            f.why.vec_rank = Some(i + 1);
            f.why.similarity = f64::from(*sim);
        } else if add > 0.0 {
            found.push(Found {
                hit: h.clone(),
                score: add,
                place: 0,
                why: Why {
                    text_rank: None,
                    coverage: 0.0,
                    vec_rank: Some(i + 1),
                    similarity: f64::from(*sim),
                    cosine: Some(f64::from(*sim)),
                    matched: 0,
                    fused: 0.0,
                    via: None,
                    pinned: false,
                    recent: false,
                    stale: h.chunk.stale,
                },
            });
        }
    }
    for f in &mut found {
        f.why.fused = f.score;
        let (score, pinned, recent) = weight(&f.hit, f.score, now_ms);
        (f.score, f.why.pinned, f.why.recent) = (score, pinned, recent);
    }
    found.sort_by(|a, b| b.score.total_cmp(&a.score));
    found
}

/// One more step along the links of the best chunks.
async fn along_links(db: &Db, found: &[Found], ask: Ask) -> Result<Vec<Found>> {
    let leaders: Vec<&Found> = found.iter().take(LEADING).collect();
    let mut notes: Vec<i64> = leaders.iter().map(|f| f.hit.chunk.note_id).collect();
    notes.dedup();
    let mut extra: Vec<Found> = Vec::new();
    for (from, h) in db.memory_linked_chunks(notes, ask.bot, PER_LINKED).await? {
        if found
            .iter()
            .chain(&extra)
            .any(|f| f.hit.chunk.id == h.chunk.id)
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
                vec_rank: None,
                similarity: 0.0,
                cosine: None,
                matched: 0,
                fused: 0.0,
                via: Some(lead.hit.title.clone()),
                pinned,
                recent,
                stale: h.chunk.stale,
            },
            hit: h,
        });
    }
    Ok(extra)
}

/// Everything a search finds for `query`, before the threshold and the limit (the test bench shows this, FR-mem-33).
pub async fn search_all(
    db: &Db,
    meaning: Option<&Semantic>,
    query: &str,
    ask: Ask,
) -> Result<Vec<Found>> {
    let words = by_words(db, query, ask.bot).await?;
    let near = by_meaning(db, meaning, query, ask.bot, &words).await?;
    let mut found = fused(&words, &near, ask.now_ms);
    let extra = along_links(db, &found, ask).await?;
    found.extend(extra);
    found.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then(a.hit.chunk.id.cmp(&b.hit.chunk.id))
    });
    for (i, f) in found.iter_mut().enumerate() {
        f.place = i + 1;
    }
    Ok(found)
}

/// Search the notes for `query` by words and, with `meaning`, by meaning: the best chunks, best first, each above [`MIN_SCORE`].
pub async fn search(
    db: &Db,
    meaning: Option<&Semantic>,
    query: &str,
    ask: Ask,
) -> Result<Vec<Found>> {
    let mut found = search_all(db, meaning, query, ask).await?;
    found.retain(|f| f.score >= MIN_SCORE);
    found.truncate(ask.limit);
    for (i, f) in found.iter_mut().enumerate() {
        f.place = i + 1;
    }
    Ok(found)
}

#[cfg(test)]
#[path = "search_tests.rs"]
mod tests;
