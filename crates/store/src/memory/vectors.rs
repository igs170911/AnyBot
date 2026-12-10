//! The vectors of the chunks (search by meaning, #137): which chunks still need one, storing them, reading them back, and the chunks a vector search found.

use rusqlite::params;

use super::query::{HIT_COLS, VISIBLE, hit_from_row};
use crate::Db;
use crate::error::Result;
use crate::memory::ChunkHit;

/// A chunk that has no vector of the current model yet, with the text to embed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToEmbed {
    /// The chunk.
    pub chunk_id: i64,
    /// Its note.
    pub note_id: i64,
    /// Its note's title, heading and text.
    pub text: String,
}

/// A stored vector.
#[derive(Debug, Clone, PartialEq)]
pub struct ChunkVec {
    /// The chunk.
    pub chunk_id: i64,
    /// Its note.
    pub note_id: i64,
    /// Little-endian f32 values.
    pub vec: Vec<u8>,
}

impl Db {
    /// Up to `limit` chunks of live notes without a vector made by `model`.
    pub async fn memory_to_embed(&self, model: &str, limit: usize) -> Result<Vec<ToEmbed>> {
        let model = model.to_owned();
        let limit = i64::try_from(limit).unwrap_or(64);
        self.read(move |c| {
            let mut st = c.prepare(
                "SELECT c.id, n.title, c.heading, c.body, c.note_id FROM note_chunks c
                 JOIN notes n ON n.id = c.note_id
                 LEFT JOIN chunk_vectors v ON v.chunk_id = c.id AND v.model = ?1
                 WHERE n.deleted_ms IS NULL AND v.chunk_id IS NULL
                 ORDER BY c.id LIMIT ?2",
            )?;
            let rows = st.query_map(params![model, limit], |r| {
                let (title, heading, body): (String, String, String) =
                    (r.get(1)?, r.get(2)?, r.get(3)?);
                let head = if heading.is_empty() || heading == title {
                    title
                } else {
                    format!("{title} › {heading}")
                };
                Ok(ToEmbed {
                    chunk_id: r.get(0)?,
                    note_id: r.get(4)?,
                    text: format!("{head}\n{body}"),
                })
            })?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        })
        .await
    }

    /// Store vectors made by `model`; a chunk gone in the meantime is skipped.
    pub async fn memory_put_vectors(&self, model: &str, vecs: Vec<(i64, Vec<u8>)>) -> Result<()> {
        let model = model.to_owned();
        self.write(move |c| {
            let tx = c.transaction()?;
            {
                let mut st = tx.prepare(
                    "INSERT OR REPLACE INTO chunk_vectors (chunk_id, model, vec)
                     SELECT ?1, ?2, ?3 WHERE EXISTS (SELECT 1 FROM note_chunks WHERE id = ?1)",
                )?;
                for (id, v) in &vecs {
                    st.execute(params![id, model, v])?;
                }
            }
            tx.commit()?;
            Ok(())
        })
        .await
    }

    /// Every vector made by `model`, of live notes.
    pub async fn memory_vectors(&self, model: &str) -> Result<Vec<ChunkVec>> {
        let model = model.to_owned();
        self.read(move |c| {
            let mut st = c.prepare(
                "SELECT v.chunk_id, c.note_id, v.vec FROM chunk_vectors v
                 JOIN note_chunks c ON c.id = v.chunk_id JOIN notes n ON n.id = c.note_id
                 WHERE v.model = ?1 AND n.deleted_ms IS NULL ORDER BY v.chunk_id",
            )?;
            let rows = st.query_map([model], |r| {
                Ok(ChunkVec {
                    chunk_id: r.get(0)?,
                    note_id: r.get(1)?,
                    vec: r.get(2)?,
                })
            })?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        })
        .await
    }

    /// The models that have vectors, with how many each.
    pub async fn memory_vector_models(&self) -> Result<Vec<(String, i64)>> {
        self.read(|c| {
            let mut st = c.prepare(
                "SELECT model, COUNT(*) FROM chunk_vectors GROUP BY model ORDER BY model",
            )?;
            let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        })
        .await
    }

    /// How many chunks of live notes have a vector of `model`, and how many there are.
    pub async fn memory_vector_count(&self, model: &str) -> Result<(i64, i64)> {
        let model = model.to_owned();
        self.read(move |c| {
            Ok(c.query_row(
                "SELECT COUNT(v.chunk_id), COUNT(*) FROM note_chunks c
                 JOIN notes n ON n.id = c.note_id
                 LEFT JOIN chunk_vectors v ON v.chunk_id = c.id AND v.model = ?1
                 WHERE n.deleted_ms IS NULL",
                [model],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?)
        })
        .await
    }

    /// The chunks `ids` that `bot` sees in live notes, in the order given.
    pub async fn memory_chunk_hits(
        &self,
        ids: Vec<i64>,
        bot: Option<i64>,
    ) -> Result<Vec<ChunkHit>> {
        self.read(move |c| {
            let sql = format!(
                "SELECT {HIT_COLS}, 0.0 FROM note_chunks c JOIN notes n ON n.id = c.note_id
                 WHERE c.id = ?2 AND n.deleted_ms IS NULL AND {VISIBLE}"
            );
            let mut st = c.prepare(&sql)?;
            let mut out = Vec::new();
            for id in ids {
                let mut rows = st.query_map(params![bot, id], hit_from_row)?;
                if let Some(hit) = rows.next() {
                    out.push(hit?);
                }
            }
            Ok(out)
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use crate::{ChunkIn, Db, MemSave};

    fn save(title: &str, bodies: &[&str], owner: Option<i64>) -> MemSave {
        MemSave {
            note_id: None,
            title: Some(title.into()),
            kind: None,
            scope: Some(if owner.is_some() { "bot" } else { "all" }.into()),
            owner_bot: owner,
            pinned: None,
            body: bodies.join("\n\n"),
            made_by: "user".into(),
            author: "user".into(),
            from: None,
            new_version: true,
            chunks: bodies
                .iter()
                .map(|b| ChunkIn {
                    heading: String::new(),
                    body: (*b).into(),
                    stale: false,
                    index: (*b).into(),
                })
                .collect(),
            links: vec![],
        }
    }

    // FR-mem-9, NFR-mem-6
    #[tokio::test]
    async fn vectors_are_kept_per_model_and_go_with_their_chunk() {
        let dir = crate::scratch::path("memory-tests", "vectors");
        let db = Db::open(&dir).unwrap();
        let a = db
            .memory_save(save("A", &["one", "two"], None))
            .await
            .unwrap();
        let todo = db.memory_to_embed("m1", 10).await.unwrap();
        assert_eq!(todo.len(), 2);
        assert_eq!(todo[0].text, "A\none");
        let ids: Vec<i64> = todo.iter().map(|t| t.chunk_id).collect();
        db.memory_put_vectors("m1", vec![(ids[0], vec![1, 2, 3, 4]), (999, vec![0; 4])])
            .await
            .unwrap();
        assert_eq!(db.memory_vector_count("m1").await.unwrap(), (1, 2));
        assert_eq!(db.memory_to_embed("m1", 10).await.unwrap().len(), 1);
        // another model needs all of them again
        assert_eq!(db.memory_to_embed("m2", 10).await.unwrap().len(), 2);
        let v = db.memory_vectors("m1").await.unwrap();
        assert_eq!(v.len(), 1);
        assert_eq!((v[0].note_id, v[0].vec.clone()), (a.id, vec![1, 2, 3, 4]));
        // the chunk changes: its vector goes with it
        let mut s = save("A", &["three"], None);
        s.note_id = Some(a.id);
        db.memory_save(s).await.unwrap();
        assert!(db.memory_vectors("m1").await.unwrap().is_empty());
        // a deleted note's vectors are not read
        let b = db.memory_save(save("B", &["four"], None)).await.unwrap();
        let t = db.memory_to_embed("m1", 10).await.unwrap();
        db.memory_put_vectors("m1", t.iter().map(|x| (x.chunk_id, vec![0; 4])).collect())
            .await
            .unwrap();
        db.memory_delete(b.id).await.unwrap();
        assert_eq!(db.memory_vectors("m1").await.unwrap().len(), 1);
    }

    // FR-mem-10
    #[tokio::test]
    async fn every_committed_change_to_the_notes_moves_the_generation_on() {
        let dir = crate::scratch::path("memory-tests", "generation");
        let db = Db::open(&dir).unwrap();
        let mut changes = db.memory_changes();
        assert_eq!(db.memory_generation(), 0);
        let a = db.memory_save(save("A", &["one"], None)).await.unwrap();
        assert_eq!(db.memory_generation(), 1);
        assert!(changes.has_changed().unwrap());
        changes.mark_unchanged();
        db.memory_delete(a.id).await.unwrap();
        db.memory_restore(a.id).await.unwrap();
        db.memory_purge(0).await.unwrap();
        assert_eq!(db.memory_generation(), 4);
        assert!(changes.has_changed().unwrap());
    }

    // FR-mem-14
    #[tokio::test]
    async fn hits_of_a_vector_search_keep_the_order_and_what_the_bot_sees() {
        let dir = crate::scratch::path("memory-tests", "vector-hits");
        let db = Db::open(&dir).unwrap();
        db.memory_save(save("shared", &["x"], None)).await.unwrap();
        db.memory_save(save("mine", &["y"], Some(7))).await.unwrap();
        let ids: Vec<i64> = db
            .memory_to_embed("m", 10)
            .await
            .unwrap()
            .iter()
            .map(|t| t.chunk_id)
            .collect();
        let rev: Vec<i64> = ids.iter().rev().copied().collect();
        let all = db.memory_chunk_hits(rev.clone(), None).await.unwrap();
        assert_eq!(all.iter().map(|h| h.chunk.id).collect::<Vec<_>>(), rev);
        let other = db.memory_chunk_hits(rev, Some(8)).await.unwrap();
        assert_eq!(other.len(), 1);
        assert_eq!(other[0].title, "shared");
    }
}
