//! The memory map's lines (FR-mem-36): each note's most alike notes, kept so only a changed note is worked out again, and every `[[link]]` between live notes.

use rusqlite::params;

use crate::Db;
use crate::error::Result;

impl Db {
    /// Replace the most-alike lists of these notes (`(note, [(other, score)])`).
    pub async fn memory_set_similar(&self, lists: Vec<(i64, Vec<(i64, f64)>)>) -> Result<()> {
        self.write(move |c| {
            let tx = c.transaction()?;
            {
                let mut del = tx.prepare("DELETE FROM note_similar WHERE note_id = ?1")?;
                let mut ins = tx.prepare(
                    "INSERT OR REPLACE INTO note_similar (note_id, other_id, score)
                     SELECT ?1, ?2, ?3
                     WHERE EXISTS (SELECT 1 FROM notes WHERE id = ?1)
                       AND EXISTS (SELECT 1 FROM notes WHERE id = ?2)",
                )?;
                for (note, list) in &lists {
                    del.execute([note])?;
                    for (other, score) in list {
                        ins.execute(params![note, other, score])?;
                    }
                }
            }
            tx.commit()?;
            Ok(())
        })
        .await
    }

    /// Every kept pair `(note, other, score)`, best first within a note.
    pub async fn memory_similar_lists(&self) -> Result<Vec<(i64, i64, f64)>> {
        self.read(|c| {
            let mut st = c.prepare(
                "SELECT note_id, other_id, score FROM note_similar ORDER BY note_id, score DESC",
            )?;
            let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        })
        .await
    }

    /// Every `[[link]]` from a live note to the live note with that title, as `(from, to)`.
    pub async fn memory_link_pairs(&self) -> Result<Vec<(i64, i64)>> {
        self.read(|c| {
            let mut st = c.prepare(
                "SELECT DISTINCT l.note_id, t.id FROM note_links l
                 JOIN notes f ON f.id = l.note_id AND f.deleted_ms IS NULL
                 JOIN notes t ON t.title_key = l.target_key AND t.deleted_ms IS NULL
                 WHERE t.id != l.note_id",
            )?;
            let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use crate::{ChunkIn, Db, MemSave};

    fn save(title: &str, links: &[&str]) -> MemSave {
        MemSave {
            note_id: None,
            title: Some(title.into()),
            kind: None,
            scope: Some("all".into()),
            owner_bot: None,
            pinned: None,
            body: title.into(),
            made_by: "user".into(),
            author: "user".into(),
            from: None,
            new_version: true,
            chunks: vec![ChunkIn {
                heading: String::new(),
                body: title.into(),
                stale: false,
                index: title.into(),
            }],
            links: links.iter().map(|l| (*l).to_owned()).collect(),
        }
    }

    // FR-mem-36
    #[tokio::test]
    async fn lists_are_replaced_per_note_and_links_join_live_notes() {
        let db = Db::open(&crate::scratch::path("memory-tests", "similar")).unwrap();
        let a = db
            .memory_save(save("A", &["B", "Nobody"]))
            .await
            .unwrap()
            .id;
        let b = db.memory_save(save("B", &[])).await.unwrap().id;
        let c = db.memory_save(save("C", &["A"])).await.unwrap().id;
        db.memory_set_similar(vec![(a, vec![(b, 0.9), (c, 0.5), (999, 0.4)])])
            .await
            .unwrap();
        db.memory_set_similar(vec![(b, vec![(a, 0.9)])])
            .await
            .unwrap();
        let all = db.memory_similar_lists().await.unwrap();
        assert_eq!(all, vec![(a, b, 0.9), (a, c, 0.5), (b, a, 0.9)]);
        db.memory_set_similar(vec![(a, vec![(c, 0.7)])])
            .await
            .unwrap();
        assert_eq!(db.memory_similar_lists().await.unwrap().len(), 2);
        let mut links = db.memory_link_pairs().await.unwrap();
        links.sort_unstable();
        assert_eq!(links, vec![(a, b), (c, a)]);
        db.memory_delete(b).await.unwrap();
        assert_eq!(db.memory_link_pairs().await.unwrap(), vec![(c, a)]);
    }
}
