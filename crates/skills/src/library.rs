//! A skill already in the library: its `SKILL.md` edited into a new version
//! (FR-skill-4), an older version brought back (FR-skill-22) and the zip to take away.

use std::io::Write;

use anybot_store::{Db, NewSkill, SkillFile};

use crate::error::{Error, Result};
use crate::pack::{self, Incoming, Packed};
use crate::pending;

/// Save `packed` as the next version of skill `id` (its switch and Bots stay).
async fn save_next(db: &Db, id: i64, note: &str, packed: Packed) -> Result<(i64, i64)> {
    let source = db
        .skill_get(id)
        .await?
        .map(|s| s.source)
        .unwrap_or_default();
    Ok(db
        .skill_save(NewSkill {
            id: Some(id),
            name: packed.meta.name,
            description: packed.meta.description,
            source,
            builtin_key: None,
            note: note.to_owned(),
            files: packed.files,
        })
        .await?)
}

fn incoming(files: Vec<SkillFile>) -> Vec<Incoming> {
    files
        .into_iter()
        .map(|f| Incoming::new(f.path, f.content))
        .collect()
}

/// Replace `SKILL.md` of skill `id` with `text` and keep it as a new version.
/// `None` when there is no such skill. The whole skill is checked again.
pub async fn edit_md(db: &Db, id: i64, text: &str) -> Result<Option<(i64, i64)>> {
    if db.skill_get(id).await?.is_none() {
        return Ok(None);
    }
    let mut files = incoming(
        db.skill_files(id, None)
            .await?
            .into_iter()
            .filter(|f| f.path != "SKILL.md")
            .collect(),
    );
    files.push(Incoming::new("SKILL.md", text));
    Ok(Some(save_next(db, id, "edit", pack::pack(files)?).await?))
}

/// Bring version `version` back as a new version. `None` when the skill or
/// that version does not exist.
pub async fn restore(db: &Db, id: i64, version: i64) -> Result<Option<(i64, i64)>> {
    if db.skill_get(id).await?.is_none() {
        return Ok(None);
    }
    let files = db.skill_files(id, Some(version)).await?;
    if files.is_empty() {
        return Ok(None);
    }
    let note = format!("restore {version}");
    Ok(Some(
        save_next(db, id, &note, pack::pack(incoming(files))?).await?,
    ))
}

/// The Bots that know skill `id` (the ones that know every skill, and the ticked ones).
pub async fn who_knows(db: &Db, id: i64) -> Result<Vec<(i64, String)>> {
    let row = db.skill_get(id).await?;
    pending::bots_that_would_know(db, row.as_ref()).await
}

/// The files as a zip with one folder named `folder` at the top.
pub fn export_zip(folder: &str, files: &[SkillFile]) -> Result<Vec<u8>> {
    let bad = |_| Error::bad("skill_zip_bad", &[]);
    let mut out = std::io::Cursor::new(Vec::new());
    let mut zip = zip::ZipWriter::new(&mut out);
    let opts = zip::write::SimpleFileOptions::default();
    for f in files {
        zip.start_file(format!("{folder}/{}", f.path), opts)
            .map_err(|_| Error::bad("skill_zip_bad", &[]))?;
        zip.write_all(&f.content).map_err(bad)?;
    }
    zip.finish().map_err(|_| Error::bad("skill_zip_bad", &[]))?;
    Ok(out.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    const MD: &str = "---\nname: a\ndescription: first\n---\nbody";

    async fn db_with_skill(name: &str) -> (Db, i64) {
        let db = anybot_tools::test_support::temp_db(name);
        let p = pack::pack(vec![
            Incoming::new("SKILL.md", MD),
            Incoming::new("scripts/run.py", "print(1)"),
        ])
        .unwrap();
        let id = save_next_new(&db, p).await;
        (db, id)
    }

    async fn save_next_new(db: &Db, p: Packed) -> i64 {
        db.skill_save(NewSkill {
            id: None,
            name: p.meta.name,
            description: p.meta.description,
            source: "manual".into(),
            builtin_key: None,
            note: String::new(),
            files: p.files,
        })
        .await
        .unwrap()
        .0
    }

    // FR-skill-4
    #[tokio::test]
    async fn an_edit_is_a_new_version_and_the_old_one_stays() {
        let (db, id) = db_with_skill("lib-edit").await;
        let md = MD.replace("first", "second");
        assert_eq!(edit_md(&db, id, &md).await.unwrap(), Some((id, 2)));
        let row = db.skill_get(id).await.unwrap().unwrap();
        assert_eq!((row.version, row.description.as_str()), (2, "second"));
        assert_eq!(row.scripts, 1);
        let old = db.skill_files(id, Some(1)).await.unwrap();
        assert!(old.iter().any(|f| f.content == MD.as_bytes()));
    }

    // NFR-skill-4
    #[tokio::test]
    async fn an_edit_without_a_name_is_refused() {
        let (db, id) = db_with_skill("lib-refused").await;
        assert!(edit_md(&db, id, "no front matter").await.is_err());
        assert_eq!(db.skill_get(id).await.unwrap().unwrap().version, 1);
        assert_eq!(edit_md(&db, 999, MD).await.unwrap(), None);
    }

    // FR-skill-22
    #[tokio::test]
    async fn going_back_makes_a_new_version_and_keeps_the_switch() {
        let (db, id) = db_with_skill("lib-back").await;
        db.skill_set_enabled(id, false).await.unwrap();
        edit_md(&db, id, &MD.replace("first", "second"))
            .await
            .unwrap();
        assert_eq!(restore(&db, id, 1).await.unwrap(), Some((id, 3)));
        let row = db.skill_get(id).await.unwrap().unwrap();
        assert_eq!((row.description.as_str(), row.enabled), ("first", false));
        assert_eq!(db.skill_versions(id).await.unwrap()[0].note, "restore 1");
        assert_eq!(restore(&db, id, 9).await.unwrap(), None);
    }

    #[test]
    fn the_zip_reads_back_as_the_same_skill() {
        let files = vec![
            SkillFile::new("SKILL.md", MD.as_bytes().to_vec()),
            SkillFile::new("scripts/run.py", b"print(1)".to_vec()),
        ];
        let zip = export_zip("a", &files).unwrap();
        let back = crate::upload::from_zip(&zip).unwrap();
        let mut paths: Vec<_> = back.iter().map(|f| f.path.as_str()).collect();
        paths.sort_unstable();
        assert_eq!(paths, ["SKILL.md", "scripts/run.py"]);
    }
}
