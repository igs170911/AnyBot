//! Skills waiting for the user's 「install」 and where an installed skill came
//! from (FR-skill-6, NFR-skill-5).

use rusqlite::{OptionalExtension, params};

use super::SkillFile;
use crate::Db;
use crate::error::Result;
use crate::settings::now_ms;

/// A skill that was brought in and has not been confirmed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pending {
    /// Row id.
    pub id: i64,
    /// `upload`, `github`, `market`…; becomes the skill's source.
    pub source: String,
    /// Where it came from (a URL, `owner/repo/path`, a market key).
    pub source_ref: String,
    /// Fingerprint of what was fetched.
    pub source_hash: String,
    /// From its SKILL.md.
    pub name: String,
    /// From its SKILL.md.
    pub description: String,
    /// When it was brought in.
    pub created_ms: i64,
}

/// What to keep until the user confirms.
#[derive(Debug, Clone)]
pub struct NewPending {
    /// See [`Pending::source`].
    pub source: String,
    /// See [`Pending::source_ref`].
    pub source_ref: String,
    /// See [`Pending::source_hash`].
    pub source_hash: String,
    /// Name.
    pub name: String,
    /// Description.
    pub description: String,
    /// Its files, already checked.
    pub files: Vec<SkillFile>,
}

/// Where an installed skill came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Origin {
    /// The skill's id.
    pub skill_id: i64,
    /// What it was installed from.
    pub source_ref: String,
    /// Fingerprint when it was installed.
    pub source_hash: String,
    /// Its built-in key, if it is one.
    pub builtin_key: Option<String>,
}

fn pending_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Pending> {
    Ok(Pending {
        id: r.get(0)?,
        source: r.get(1)?,
        source_ref: r.get(2)?,
        source_hash: r.get(3)?,
        name: r.get(4)?,
        description: r.get(5)?,
        created_ms: r.get(6)?,
    })
}

const PENDING_COLS: &str = "id, source, source_ref, source_hash, name, description, created_ms";

impl Db {
    /// Keep a skill until the user confirms it.
    pub async fn pending_add(&self, p: NewPending) -> Result<i64> {
        self.write(move |c| {
            let tx = c.transaction()?;
            tx.execute(
                "INSERT INTO skill_pending (source, source_ref, source_hash, name, description, created_ms) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![p.source, p.source_ref, p.source_hash, p.name, p.description, now_ms()],
            )?;
            let id = tx.last_insert_rowid();
            let mut st = tx.prepare(
                "INSERT INTO skill_pending_files (pending_id, path, content, hash) VALUES (?1, ?2, ?3, ?4)",
            )?;
            for f in &p.files {
                st.execute(params![id, f.path, f.content, f.hash])?;
            }
            drop(st);
            tx.commit()?;
            Ok(id)
        })
        .await
    }

    /// One waiting skill.
    pub async fn pending_get(&self, id: i64) -> Result<Option<Pending>> {
        self.read(move |c| {
            let sql = format!("SELECT {PENDING_COLS} FROM skill_pending WHERE id = ?1");
            Ok(c.query_row(&sql, [id], pending_row).optional()?)
        })
        .await
    }

    /// The files of a waiting skill.
    pub async fn pending_files(&self, id: i64) -> Result<Vec<SkillFile>> {
        self.read(move |c| pending_files(c, id)).await
    }

    /// Take a waiting skill out (to install it): it is gone after this, so a
    /// second click finds nothing.
    pub async fn pending_take(&self, id: i64) -> Result<Option<(Pending, Vec<SkillFile>)>> {
        self.write(move |c| {
            let tx = c.transaction()?;
            let sql = format!("SELECT {PENDING_COLS} FROM skill_pending WHERE id = ?1");
            let Some(p) = tx.query_row(&sql, [id], pending_row).optional()? else {
                return Ok(None);
            };
            let files = pending_files(&tx, id)?;
            tx.execute("DELETE FROM skill_pending WHERE id = ?1", [id])?;
            tx.commit()?;
            Ok(Some((p, files)))
        })
        .await
    }

    /// Throw a waiting skill away.
    pub async fn pending_remove(&self, id: i64) -> Result<bool> {
        self.write(move |c| Ok(c.execute("DELETE FROM skill_pending WHERE id = ?1", [id])? > 0))
            .await
    }

    /// Throw away what has waited since before `before_ms`.
    pub async fn pending_purge(&self, before_ms: i64) -> Result<usize> {
        self.write(move |c| {
            Ok(c.execute(
                "DELETE FROM skill_pending WHERE created_ms < ?1",
                [before_ms],
            )?)
        })
        .await
    }

    /// Record where an installed skill came from.
    pub async fn skill_set_origin(
        &self,
        id: i64,
        source: &str,
        source_ref: &str,
        source_hash: &str,
    ) -> Result<()> {
        let (s, r, h) = (
            source.to_owned(),
            source_ref.to_owned(),
            source_hash.to_owned(),
        );
        self.write(move |c| {
            c.execute(
                "UPDATE skills SET source = ?2, source_ref = ?3, source_hash = ?4 WHERE id = ?1",
                params![id, s, r, h],
            )?;
            Ok(())
        })
        .await
    }

    /// Where every skill in the library came from.
    pub async fn skill_origins(&self) -> Result<Vec<Origin>> {
        self.read(|c| {
            let mut st = c.prepare(
                "SELECT id, source_ref, source_hash, builtin_key FROM skills WHERE deleted_ms IS NULL ORDER BY id",
            )?;
            let rows = st.query_map([], |r| {
                Ok(Origin {
                    skill_id: r.get(0)?,
                    source_ref: r.get(1)?,
                    source_hash: r.get(2)?,
                    builtin_key: r.get(3)?,
                })
            })?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }
}

fn pending_files(c: &rusqlite::Connection, id: i64) -> Result<Vec<SkillFile>> {
    let mut st = c.prepare(
        "SELECT path, content, hash FROM skill_pending_files WHERE pending_id = ?1 ORDER BY path",
    )?;
    let rows = st.query_map([id], |r| {
        Ok(SkillFile {
            path: r.get(0)?,
            content: r.get(1)?,
            hash: r.get(2)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::temp_dir;

    fn new(name: &str) -> NewPending {
        NewPending {
            source: "upload".into(),
            source_ref: String::new(),
            source_hash: "h".into(),
            name: name.into(),
            description: "d".into(),
            files: vec![SkillFile::new("SKILL.md", b"x".to_vec())],
        }
    }

    #[tokio::test]
    async fn a_pending_skill_is_taken_once_and_not_in_the_library() {
        let db = Db::open(&temp_dir("pending-take")).unwrap();
        let id = db.pending_add(new("a")).await.unwrap();
        assert!(db.skills_list(false).await.unwrap().is_empty());
        assert_eq!(db.pending_files(id).await.unwrap().len(), 1);
        let (p, files) = db.pending_take(id).await.unwrap().unwrap();
        assert_eq!((p.name.as_str(), files.len()), ("a", 1));
        assert!(db.pending_take(id).await.unwrap().is_none());
        assert!(db.pending_get(id).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn old_pending_skills_are_purged() {
        let db = Db::open(&temp_dir("pending-purge")).unwrap();
        let id = db.pending_add(new("a")).await.unwrap();
        assert_eq!(db.pending_purge(i64::MAX).await.unwrap(), 1);
        assert!(db.pending_get(id).await.unwrap().is_none());
    }
}
