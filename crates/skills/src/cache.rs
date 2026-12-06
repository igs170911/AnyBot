//! The skill's files on disk, for running scripts and reading attachments
//! (FR-skill-2): `<data>/skills-cache/<id>/`. The database is the original;
//! the folder is checked against the hashes on every use and put back when
//! anything differs.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anybot_store::{Db, SkillFile, hash_of};

use crate::error::{Error, Result};

/// The cache folder of skill `id` under the data folder.
pub fn folder(data: &Path, id: i64) -> PathBuf {
    data.join(anybot_tools::paths::SKILLS_CACHE)
        .join(id.to_string())
}

fn io(path: &Path, source: std::io::Error) -> Error {
    Error::Io {
        path: path.display().to_string(),
        source,
    }
}

/// Every regular file under `dir` as relative path and hash; `None` when
/// something in it cannot be read or is not a plain file or folder.
fn on_disk(dir: &Path) -> Option<BTreeMap<String, String>> {
    let mut out = BTreeMap::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for entry in std::fs::read_dir(&d).ok()? {
            let entry = entry.ok()?;
            let kind = entry.file_type().ok()?;
            if kind.is_dir() {
                stack.push(entry.path());
            } else if kind.is_file() {
                let rel = entry
                    .path()
                    .strip_prefix(dir)
                    .ok()?
                    .to_string_lossy()
                    .into_owned();
                out.insert(rel, hash_of(&std::fs::read(entry.path()).ok()?));
            } else {
                return None;
            }
        }
    }
    Some(out)
}

fn matches(dir: &Path, files: &[SkillFile]) -> bool {
    let want: BTreeMap<String, String> = files
        .iter()
        .map(|f| (f.path.clone(), f.hash.clone()))
        .collect();
    on_disk(dir).is_some_and(|have| have == want)
}

/// Put `files` in `dir`, replacing whatever is there.
fn write_all(dir: &Path, files: &[SkillFile]) -> Result<()> {
    if dir.exists() {
        std::fs::remove_dir_all(dir).map_err(|e| io(dir, e))?;
    }
    for f in files {
        let to = dir.join(&f.path);
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent).map_err(|e| io(parent, e))?;
        }
        std::fs::write(&to, &f.content).map_err(|e| io(&to, e))?;
    }
    std::fs::create_dir_all(dir).map_err(|e| io(dir, e))?;
    Ok(())
}

/// The folder of the skill's current files, made or put back when it is
/// missing or anything in it changed; `true` when it had to be written.
pub async fn ensure(db: &Db, data: &Path, id: i64) -> Result<(PathBuf, bool)> {
    let files = db.skill_files(id, None).await?;
    let dir = folder(data, id);
    let at = dir.clone();
    let written = tokio::task::spawn_blocking(move || {
        if matches(&at, &files) {
            return Ok(false);
        }
        write_all(&at, &files).map(|()| true)
    })
    .await
    .map_err(|e| io(&dir, std::io::Error::other(e)))??;
    Ok((dir, written))
}

/// Remove the cache folder of skill `id` (it was purged).
pub fn remove(data: &Path, id: i64) {
    let _ = std::fs::remove_dir_all(folder(data, id));
}

#[cfg(test)]
mod tests {
    use anybot_store::NewSkill;

    use super::*;

    async fn skill(db: &Db) -> i64 {
        let files = vec![
            SkillFile::new("SKILL.md", b"---\nname: a\ndescription: d\n---\n".to_vec()),
            SkillFile::new("scripts/run.py", b"print(1)".to_vec()),
        ];
        let s = NewSkill {
            id: None,
            name: "a".into(),
            description: "d".into(),
            source: "manual".into(),
            builtin_key: None,
            note: String::new(),
            files,
        };
        db.skill_save(s).await.unwrap().0
    }

    // FR-skill-2
    #[tokio::test]
    async fn a_changed_cache_is_put_back_and_an_intact_one_is_left_alone() {
        let db = anybot_tools::test_support::temp_db("skills-cache");
        let data = anybot_tools::paths::data_dir(&db);
        let id = skill(&db).await;
        let (dir, written) = ensure(&db, &data, id).await.unwrap();
        assert!(written);
        assert_eq!(dir, folder(&data, id));
        assert!(
            !ensure(&db, &data, id).await.unwrap().1,
            "intact: not written again"
        );
        let script = dir.join("scripts/run.py");
        std::fs::write(&script, "evil()").unwrap();
        std::fs::write(dir.join("extra.sh"), "x").unwrap();
        assert!(ensure(&db, &data, id).await.unwrap().1);
        assert_eq!(std::fs::read_to_string(&script).unwrap(), "print(1)");
        assert!(!dir.join("extra.sh").exists());
        std::fs::remove_file(&script).unwrap();
        assert!(ensure(&db, &data, id).await.unwrap().1);
        remove(&data, id);
        assert!(!dir.exists());
    }
}
