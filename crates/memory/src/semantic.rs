//! Search by meaning (FR-mem-10, 14, NFR-mem-1, 6): the vectors of every chunk,
//! made in the background with the [`Embedder`] and kept in the database, and a
//! copy in memory as int8 that a question is compared with (#66: 100k chunks in
//! about 35 ms). Until the model is ready the memory searches by words only.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;

use anybot_store::Db;
use anybot_tools::{EmbedState, Embedder};
use tokio::sync::Notify;

use crate::notes::Result;
use crate::similar::{self, Lists};

mod index;

use index::Index;
pub use index::{decode, encode};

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

/// Search by meaning: the model, the vectors and the background that keeps them up to date.
pub struct Semantic {
    db: Db,
    emb: RwLock<Arc<dyn Embedder>>,
    index: RwLock<Index>,
    counts: Mutex<(i64, i64)>,
    /// The notes' generation ([`Db::memory_generation`]) the last full sync started from;
    /// `u64::MAX` before the first. Behind the database's means `counts` are old and
    /// new chunks may have no vector yet, so the status is not 「就緒」.
    synced: AtomicU64,
    wake: Notify,
    lists: RwLock<Lists>,
    /// The chunks each note had when its list was last worked out; `None` before the kept lists are read.
    sigs: Mutex<Option<HashMap<i64, Vec<i64>>>>,
    /// The vectors in memory changed since the lists were last looked at.
    dirty: AtomicBool,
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
            emb: RwLock::new(emb),
            index: RwLock::new(Index::default()),
            counts: Mutex::new((0, 0)),
            synced: AtomicU64::new(u64::MAX),
            wake: Notify::new(),
            lists: RwLock::new(Lists::new()),
            sigs: Mutex::new(None),
            dirty: AtomicBool::new(true),
        })
    }

    /// Keep the vectors up to date in the background, for as long as the program runs.
    pub fn start(self: &Arc<Self>) {
        // every committed change to the notes wakes the loop at once (not after `LOOK_EVERY`)
        let me = self.clone();
        let mut changes = self.db.memory_changes();
        tokio::spawn(async move {
            while changes.changed().await.is_ok() {
                me.wake.notify_one();
            }
        });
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

    /// The model in use now.
    pub fn embedder(&self) -> Arc<dyn Embedder> {
        match self.emb.read() {
            Ok(e) => e.clone(),
            Err(p) => p.into_inner().clone(),
        }
    }

    fn set_counts(&self, have: i64, total: i64) {
        if let Ok(mut c) = self.counts.lock() {
            *c = (have, total);
        }
    }

    /// Use another model from now on (FR-mem-10). Vectors of one model are never compared with
    /// another's: what is in memory is dropped (so a search is words only until the new model has
    /// made some), the rows of the old model stay until the background has made them again, chunk
    /// by chunk, and the lists of alike notes are worked out again from the new vectors.
    pub fn set_embedder(&self, emb: Arc<dyn Embedder>) {
        if let Ok(mut e) = self.emb.write() {
            *e = emb;
        }
        if let Ok(mut i) = self.index.write() {
            *i = Index::default();
        }
        self.set_counts(0, 0);
        self.synced.store(u64::MAX, Ordering::Relaxed);
        if let Ok(mut l) = self.lists.write() {
            l.clear();
        }
        if let Ok(mut g) = self.sigs.lock() {
            *g = Some(HashMap::new());
        }
        self.dirty.store(true, Ordering::Relaxed);
        self.wake.notify_one();
    }

    /// Notes changed: look for chunks without a vector now.
    pub fn changed(&self) {
        self.wake.notify_one();
    }

    /// Make the model ready, then give every chunk a vector (in batches).
    pub async fn sync(&self) -> std::result::Result<(), String> {
        let emb = self.embedder();
        if emb.state() != EmbedState::Ready {
            // fetched on first use: not before there is a note to search
            let (_, total) = self
                .db
                .memory_vector_count(emb.model())
                .await
                .map_err(|e| e.to_string())?;
            if total == 0 {
                return Ok(());
            }
        }
        emb.prepare().await?;
        // taken before looking for chunks: a note written during this sync leaves it behind
        let generation = self.db.memory_generation();
        let model = emb.model().to_owned();
        let stale = self.index.read().map_or(true, |i| i.model != model);
        if stale {
            self.reload(&model).await.map_err(|e| e.to_string())?;
        }
        // rows of another model count as not made yet: the page shows the rebuild as it goes
        let (have, total) = self
            .db
            .memory_vector_count(&model)
            .await
            .map_err(|e| e.to_string())?;
        self.set_counts(have, total);
        loop {
            let n = self.step(&emb, &model).await.map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            let (have, total) = self.counts.lock().map_or((0, 0), |c| *c);
            self.set_counts(have + i64::try_from(n).unwrap_or(0), total);
        }
        let (have, total) = self
            .db
            .memory_vector_count(&model)
            .await
            .map_err(|e| e.to_string())?;
        if let Ok(mut c) = self.counts.lock() {
            *c = (have, total);
        }
        self.synced.store(generation, Ordering::Relaxed);
        let held = self.index.read().map_or(0, |i| i.ids.len());
        if usize::try_from(have).unwrap_or(0) < held {
            // chunks were changed or deleted: their rows are gone from the database
            self.reload(&model).await.map_err(|e| e.to_string())?;
        }
        if self.dirty.swap(false, Ordering::Relaxed) {
            self.refresh_similar().await.map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    /// Work out again the most-alike lists of the notes whose chunks changed (FR-mem-36).
    async fn refresh_similar(&self) -> Result<()> {
        let (all, now) = self.index.read().map(|i| i.notes()).unwrap_or_default();
        let seen = self.sigs.lock().ok().and_then(|g| g.clone());
        let seen = match seen {
            Some(s) => s,
            None => {
                // the lists kept from before count as worked out for the chunks there now
                let mut lists = Lists::new();
                for (a, b, score) in self.db.memory_similar_lists().await? {
                    lists.entry(a).or_default().push((b, score as f32));
                }
                let s = now
                    .iter()
                    .filter(|(n, _)| lists.contains_key(n))
                    .map(|(n, c)| (*n, c.clone()))
                    .collect();
                if let Ok(mut l) = self.lists.write() {
                    *l = lists;
                }
                s
            }
        };
        let mut changed: HashSet<i64> = now
            .iter()
            .filter(|(n, c)| seen.get(n) != Some(c))
            .map(|(n, _)| *n)
            .collect();
        changed.extend(seen.keys().filter(|n| !now.contains_key(n)));
        if !changed.is_empty() {
            let mut lists = self.lists.read().map(|l| l.clone()).unwrap_or_default();
            let gone: Vec<i64> = changed
                .iter()
                .filter(|n| !all.contains_key(n))
                .copied()
                .collect();
            let (lists, redone) = tokio::task::spawn_blocking(move || {
                let redone = similar::update(&mut lists, &changed, &all);
                (lists, redone)
            })
            .await
            .unwrap_or_default();
            let mut rows: Vec<(i64, Vec<(i64, f64)>)> =
                gone.into_iter().map(|n| (n, Vec::new())).collect();
            for id in redone {
                let list = lists.get(&id).cloned().unwrap_or_default();
                rows.push((
                    id,
                    list.into_iter().map(|(o, s)| (o, f64::from(s))).collect(),
                ));
            }
            self.db.memory_set_similar(rows).await?;
            if let Ok(mut l) = self.lists.write() {
                *l = lists;
            }
        }
        if let Ok(mut g) = self.sigs.lock() {
            *g = Some(now);
        }
        Ok(())
    }

    async fn reload(&self, model: &str) -> Result<()> {
        let rows = self.db.memory_vectors(model).await?;
        let mut index = Index::of(model);
        for r in rows {
            index.push(r.chunk_id, r.note_id, &decode(&r.vec));
        }
        if let Ok(mut i) = self.index.write() {
            *i = index;
        }
        self.dirty.store(true, Ordering::Relaxed);
        Ok(())
    }

    /// Embed one batch of chunks that have no vector; how many there were.
    async fn step(&self, emb: &Arc<dyn Embedder>, model: &str) -> Result<usize> {
        let todo = self.db.memory_to_embed(model, BATCH).await?;
        if todo.is_empty() {
            return Ok(0);
        }
        let texts: Vec<String> = todo.iter().map(|t| t.text.clone()).collect();
        let Ok(vecs) = emb.embed(texts, false).await else {
            return Ok(0);
        };
        let rows: Vec<(i64, Vec<u8>)> = todo
            .iter()
            .zip(&vecs)
            .map(|(t, v)| (t.chunk_id, encode(v)))
            .collect();
        self.db.memory_put_vectors(model, rows).await?;
        if let Ok(mut i) = self.index.write() {
            // a switch to another model during this batch leaves these vectors in the database only
            if i.model == model {
                for (t, v) in todo.iter().zip(&vecs) {
                    i.push(t.chunk_id, t.note_id, v);
                }
            }
        }
        self.dirty.store(true, Ordering::Relaxed);
        Ok(todo.len())
    }

    /// Where search by meaning is.
    pub fn status(&self) -> Status {
        let (have, total) = self.counts.lock().map_or((0, 0), |c| *c);
        match self.embedder().state() {
            EmbedState::Missing => Status::Waiting,
            EmbedState::Fetching { done, total } => Status::Fetching { done, total },
            EmbedState::Failed(_) => Status::Failed,
            EmbedState::Ready if self.behind() || have < total => {
                Status::Indexing { done: have, total }
            }
            EmbedState::Ready => Status::Ready { chunks: have },
        }
    }

    /// Notes changed since the last sync started: some chunks may have no vector yet.
    fn behind(&self) -> bool {
        self.synced.load(Ordering::Relaxed) != self.db.memory_generation()
    }

    /// The model is ready and some chunks have vectors.
    pub fn ready(&self) -> bool {
        let emb = self.embedder();
        // never a question of one model against the vectors of another
        emb.state() == EmbedState::Ready
            && self
                .index
                .read()
                .is_ok_and(|i| !i.ids.is_empty() && i.model == emb.model())
    }

    /// The `k` chunks whose meaning is nearest to `query`, with the cosine; empty when not ready.
    pub async fn find(&self, query: &str, k: usize) -> Vec<(i64, f32)> {
        self.find_with(query, k, &[]).await.0
    }

    /// [`Semantic::find`], and the cosine of each of `also` that has a vector, near or not.
    pub async fn find_with(
        &self,
        query: &str,
        k: usize,
        also: &[i64],
    ) -> (Vec<(i64, f32)>, HashMap<i64, f32>) {
        if !self.ready() {
            return Default::default();
        }
        let Ok(mut v) = self.embedder().embed(vec![query.to_owned()], true).await else {
            return Default::default();
        };
        let Some(q) = v.pop() else {
            return Default::default();
        };
        self.index
            .read()
            .map(|i| (i.nearest(&q, k, &|_| false), i.cosines(&q, also)))
            .unwrap_or_default()
    }

    /// The `k` notes most like note `id` (by the average of their chunks), with the cosine.
    pub fn similar_notes(&self, id: i64, k: usize) -> Vec<(i64, f32)> {
        self.lists
            .read()
            .ok()
            .and_then(|l| l.get(&id).cloned())
            .map(|mut l| {
                l.truncate(k);
                l
            })
            .unwrap_or_default()
    }

    /// Every pair of notes alike by at least `floor`, once per pair (smaller id first), for the map's dashed lines.
    pub fn similar_pairs(&self, floor: f32) -> Vec<(i64, i64, f32)> {
        let Ok(lists) = self.lists.read() else {
            return Vec::new();
        };
        let mut seen: HashSet<(i64, i64)> = HashSet::new();
        let mut out: Vec<(i64, i64, f32)> = Vec::new();
        for (a, list) in lists.iter() {
            for (b, s) in list {
                let (x, y) = ((*a).min(*b), (*a).max(*b));
                if *s >= floor && seen.insert((x, y)) {
                    out.push((x, y, *s));
                }
            }
        }
        out.sort_by(|p, q| p.0.cmp(&q.0).then(p.1.cmp(&q.1)));
        out
    }
}

#[cfg(test)]
#[path = "semantic_tests.rs"]
mod tests;
