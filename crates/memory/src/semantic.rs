//! Search by meaning (FR-mem-10, 14, NFR-mem-1, 6): the vectors of every chunk,
//! made in the background with the [`Embedder`] and kept in the database, and a
//! copy in memory as int8 that a question is compared with (#66: 100k chunks in
//! about 35 ms). Until the model is ready the memory searches by words only.

use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;

use anybot_store::Db;
use anybot_tools::{EmbedState, Embedder};
use tokio::sync::Notify;

use crate::notes::Result;

/// Chunks embedded in one go (then the loop gives the thread back).
const BATCH: usize = 16;
/// How often the background looks for chunks without a vector.
const LOOK_EVERY: Duration = Duration::from_secs(5);
/// How long to wait before trying a model that failed again.
const RETRY: Duration = Duration::from_secs(600);

/// Where search by meaning is, for the memory page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    /// The model has not been asked for yet.
    Waiting,
    /// The model is coming in.
    Fetching {
        /// Bytes so far.
        done: u64,
        /// Bytes in all.
        total: u64,
    },
    /// Vectors are being made.
    Indexing {
        /// Chunks with a vector.
        done: i64,
        /// Chunks in all.
        total: i64,
    },
    /// Every chunk has a vector.
    Ready {
        /// Chunks with a vector.
        chunks: i64,
    },
    /// The model could not be fetched or run; words only.
    Failed,
}

/// `v` as little-endian bytes, the way the database keeps it.
pub fn encode(v: &[f32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

/// Bytes from [`encode`] back to numbers.
pub fn decode(b: &[u8]) -> Vec<f32> {
    b.as_chunks::<4>()
        .0
        .iter()
        .map(|c| f32::from_le_bytes(*c))
        .collect()
}

fn quantize(v: &[f32]) -> (Vec<i8>, f32) {
    let m = v.iter().fold(0f32, |a, x| a.max(x.abs()));
    if m == 0.0 {
        return (vec![0; v.len()], 0.0);
    }
    // the values are within ±127 after the division, so the cast keeps them
    let q = v.iter().map(|x| (x / m * 127.0).round() as i8).collect();
    (q, m / 127.0)
}

/// The vectors in memory: one row of `dim` int8 values per chunk.
#[derive(Debug, Default)]
struct Index {
    model: String,
    dim: usize,
    ids: Vec<i64>,
    notes: Vec<i64>,
    data: Vec<i8>,
    scale: Vec<f32>,
}

impl Index {
    fn push(&mut self, id: i64, note: i64, v: &[f32]) {
        if self.dim == 0 {
            self.dim = v.len();
        }
        if v.len() != self.dim {
            return;
        }
        let (q, s) = quantize(v);
        self.ids.push(id);
        self.notes.push(note);
        self.data.extend(q);
        self.scale.push(s);
    }

    /// The `k` rows most like `v`, most alike first, with the cosine.
    fn nearest(&self, v: &[f32], k: usize, skip: &dyn Fn(i64) -> bool) -> Vec<(i64, f32)> {
        if self.dim == 0 || v.len() != self.dim || k == 0 {
            return Vec::new();
        }
        let (q, qs) = quantize(v);
        let q: Vec<i32> = q.into_iter().map(i32::from).collect();
        let mut best: Vec<(f32, i64)> = Vec::with_capacity(k + 1);
        for (i, row) in self.data.chunks_exact(self.dim).enumerate() {
            let dot: i32 = row.iter().zip(&q).map(|(a, b)| i32::from(*a) * b).sum();
            let s = dot as f32 * self.scale[i] * qs;
            if (best.len() == k && s <= best[k - 1].0) || skip(self.notes[i]) {
                continue;
            }
            let at = best.partition_point(|b| b.0 >= s);
            best.insert(at, (s, self.ids[i]));
            best.truncate(k);
        }
        best.into_iter().map(|(s, id)| (id, s)).collect()
    }

    /// The average vector of a note's chunks (FR-mem-32, 36).
    fn note_vector(&self, note: i64) -> Option<Vec<f32>> {
        let mut sum = vec![0f32; self.dim];
        let mut n = 0;
        for (i, row) in self.data.chunks_exact(self.dim.max(1)).enumerate() {
            if self.notes[i] == note {
                n += 1;
                for (s, x) in sum.iter_mut().zip(row) {
                    *s += f32::from(*x) * self.scale[i];
                }
            }
        }
        (n > 0).then(|| crate::semantic::unit(sum))
    }
}

fn unit(mut v: Vec<f32>) -> Vec<f32> {
    let n = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    if n > 0.0 {
        v.iter_mut().for_each(|x| *x /= n);
    }
    v
}

/// Search by meaning: the model, the vectors and the background that keeps them up to date.
pub struct Semantic {
    db: Db,
    emb: Arc<dyn Embedder>,
    index: RwLock<Index>,
    counts: Mutex<(i64, i64)>,
    wake: Notify,
}

impl std::fmt::Debug for Semantic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Semantic")
    }
}

impl Semantic {
    /// Search by meaning over `db` with `emb`; nothing happens until [`Semantic::start`] or [`Semantic::sync`].
    pub fn new(db: Db, emb: Arc<dyn Embedder>) -> Arc<Self> {
        Arc::new(Self {
            db,
            emb,
            index: RwLock::new(Index::default()),
            counts: Mutex::new((0, 0)),
            wake: Notify::new(),
        })
    }

    /// Keep the vectors up to date in the background, for as long as the program runs.
    pub fn start(self: &Arc<Self>) {
        let me = self.clone();
        tokio::spawn(async move {
            loop {
                let wait = match me.sync().await {
                    Ok(()) => LOOK_EVERY,
                    Err(e) => {
                        eprintln!("memory: search by meaning: {e}");
                        RETRY
                    }
                };
                let _ = tokio::time::timeout(wait, me.wake.notified()).await;
            }
        });
    }

    /// Notes changed: look for chunks without a vector now.
    pub fn changed(&self) {
        self.wake.notify_one();
    }

    /// Make the model ready, then give every chunk a vector (in batches).
    pub async fn sync(&self) -> std::result::Result<(), String> {
        if self.emb.state() != EmbedState::Ready {
            // fetched on first use: not before there is a note to search
            let (_, total) = self
                .db
                .memory_vector_count(self.emb.model())
                .await
                .map_err(|e| e.to_string())?;
            if total == 0 {
                return Ok(());
            }
        }
        self.emb.prepare().await?;
        let model = self.emb.model().to_owned();
        let stale = self.index.read().map_or(true, |i| i.model != model);
        if stale {
            self.reload(&model).await.map_err(|e| e.to_string())?;
        }
        while self.step(&model).await.map_err(|e| e.to_string())? > 0 {}
        let (have, total) = self
            .db
            .memory_vector_count(&model)
            .await
            .map_err(|e| e.to_string())?;
        if let Ok(mut c) = self.counts.lock() {
            *c = (have, total);
        }
        let held = self.index.read().map_or(0, |i| i.ids.len());
        if usize::try_from(have).unwrap_or(0) < held {
            // chunks were changed or deleted: their rows are gone from the database
            self.reload(&model).await.map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    async fn reload(&self, model: &str) -> Result<()> {
        let rows = self.db.memory_vectors(model).await?;
        let mut index = Index {
            model: model.to_owned(),
            ..Index::default()
        };
        for r in rows {
            index.push(r.chunk_id, r.note_id, &decode(&r.vec));
        }
        if let Ok(mut i) = self.index.write() {
            *i = index;
        }
        Ok(())
    }

    /// Embed one batch of chunks that have no vector; how many there were.
    async fn step(&self, model: &str) -> Result<usize> {
        let todo = self.db.memory_to_embed(model, BATCH).await?;
        if todo.is_empty() {
            return Ok(0);
        }
        let texts: Vec<String> = todo.iter().map(|t| t.text.clone()).collect();
        let Ok(vecs) = self.emb.embed(texts, false).await else {
            return Ok(0);
        };
        let rows: Vec<(i64, Vec<u8>)> = todo
            .iter()
            .zip(&vecs)
            .map(|(t, v)| (t.chunk_id, encode(v)))
            .collect();
        self.db.memory_put_vectors(model, rows).await?;
        if let Ok(mut i) = self.index.write() {
            for (t, v) in todo.iter().zip(&vecs) {
                i.push(t.chunk_id, t.note_id, v);
            }
        }
        Ok(todo.len())
    }

    /// Where search by meaning is.
    pub fn status(&self) -> Status {
        let (have, total) = self.counts.lock().map_or((0, 0), |c| *c);
        match self.emb.state() {
            EmbedState::Missing => Status::Waiting,
            EmbedState::Fetching { done, total } => Status::Fetching { done, total },
            EmbedState::Failed(_) => Status::Failed,
            EmbedState::Ready if have < total => Status::Indexing { done: have, total },
            EmbedState::Ready => Status::Ready { chunks: have },
        }
    }

    /// The model is ready and some chunks have vectors.
    pub fn ready(&self) -> bool {
        self.emb.state() == EmbedState::Ready && self.index.read().is_ok_and(|i| !i.ids.is_empty())
    }

    /// The `k` chunks whose meaning is nearest to `query`, with the cosine; empty when not ready.
    pub async fn find(&self, query: &str, k: usize) -> Vec<(i64, f32)> {
        if !self.ready() {
            return Vec::new();
        }
        let Ok(mut v) = self.emb.embed(vec![query.to_owned()], true).await else {
            return Vec::new();
        };
        let Some(q) = v.pop() else {
            return Vec::new();
        };
        self.index
            .read()
            .map(|i| i.nearest(&q, k, &|_| false))
            .unwrap_or_default()
    }

    /// The `k` notes most like note `id` (by the average of their chunks), with the cosine.
    pub fn similar_notes(&self, id: i64, k: usize) -> Vec<(i64, f32)> {
        let Ok(index) = self.index.read() else {
            return Vec::new();
        };
        let Some(v) = index.note_vector(id) else {
            return Vec::new();
        };
        let mut out: Vec<(i64, f32)> = Vec::new();
        // each note once: ask for more chunks than notes, keep the best chunk of each
        for (chunk, s) in index.nearest(&v, k * 8 + 8, &|n| n == id) {
            if let Some(at) = index.ids.iter().position(|c| *c == chunk) {
                let note = index.notes[at];
                if !out.iter().any(|(n, _)| *n == note) {
                    out.push((note, s));
                }
            }
        }
        out.truncate(k);
        out
    }
}

#[cfg(test)]
#[path = "semantic_tests.rs"]
mod tests;
