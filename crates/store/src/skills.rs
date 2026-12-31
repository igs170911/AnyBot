//! The skill library: skills, their versions and files (wiki 91, FR-skill-2, 4).

mod links;
mod pending;
mod pending_bots;
mod stats;
pub use links::SkillUse;
pub use pending::{MarketRow, NewPending, Pending, SkillOrigin};
pub use stats::SkillStats;
#[cfg(test)]
mod tests;

use rusqlite::{Connection, OptionalExtension, Row, params};
use sha2::{Digest, Sha256};

use crate::Db;
use crate::error::{Error, Result};
use crate::settings::now_ms;

/// How long a deleted skill can still be brought back.
pub const KEEP_DELETED_MS: i64 = 30 * 24 * 3600 * 1000;

/// One row of the library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillRow {
    /// Row id; also the name of its cache folder.
    pub id: i64,
    /// Name, unique among the skills that are not deleted (ignoring case).
    pub name: String,
    /// One line for the prompt.
    pub description: String,
    /// `builtin`, `market`, `github`, `upload`, `bot` or `manual`.
    pub source: String,
    /// The built-in skill this came from.
    pub builtin_key: Option<String>,
    /// Off means no Bot is offered it.
    pub enabled: bool,
    /// The current version.
    pub version: i64,
    /// How many times a Bot used it.
    pub uses: i64,
    /// The thread of the last use.
    pub last_thread_id: Option<i64>,
    /// When it was last used, milliseconds since the Unix epoch.
    pub last_used_ms: Option<i64>,
    /// How many of its files are scripts.
    pub scripts: i64,
    /// When it was added.
    pub created_ms: i64,
    /// When it was deleted; `None` while it is in the library.
    pub deleted_ms: Option<i64>,
    /// Explicit user override for `/` menu visibility (`None` follows source/frontmatter default).
    pub slash_visible: Option<bool>,
}

/// One file of a skill version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillFile {
    /// Relative path, `SKILL.md` for the main file.
    pub path: String,
    /// The bytes.
    pub content: Vec<u8>,
    /// SHA-256 of the bytes, hex.
    pub hash: String,
}

impl SkillFile {
    /// A file with its hash worked out.
    pub fn new(path: impl Into<String>, content: Vec<u8>) -> Self {
        let hash = hash_of(&content);
        Self {
            path: path.into(),
            content,
            hash,
        }
    }
}

/// One saved version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillVersion {
    /// Number, from 1.
    pub version: i64,
    /// When it was saved.
    pub created_ms: i64,
    /// Why (`edit`, `restore 1`, `install`…).
    pub note: String,
}

/// What to save as a skill's next version (or as a new skill).
#[derive(Debug, Clone)]
pub struct NewSkill {
    /// The skill to add a version to; `None` looks for the name, then adds a skill.
    pub id: Option<i64>,
    /// Name from the SKILL.md.
    pub name: String,
    /// Description from the SKILL.md.
    pub description: String,
    /// Where it came from; kept from the first version when it is updated.
    pub source: String,
    /// Built-in key, for a built-in skill.
    pub builtin_key: Option<String>,
    /// Why this version exists.
    pub note: String,
    /// All the files; the whole set replaces the earlier version's.
    pub files: Vec<SkillFile>,
}

/// SHA-256 of `bytes`, hex.
pub fn hash_of(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .fold(String::new(), |mut s, b| {
            s.push_str(&format!("{b:02x}"));
            s
        })
}

const COLS: &str = "id, name, description, source, builtin_key, enabled, version, uses, \
    last_thread_id, last_used_ms, scripts, created_ms, deleted_ms, slash_visible";

fn from_row(r: &Row<'_>) -> rusqlite::Result<SkillRow> {
    Ok(SkillRow {
        id: r.get(0)?,
        name: r.get(1)?,
        description: r.get(2)?,
        source: r.get(3)?,
        builtin_key: r.get(4)?,
        enabled: r.get::<_, i64>(5)? != 0,
        version: r.get(6)?,
        uses: r.get(7)?,
        last_thread_id: r.get(8)?,
        last_used_ms: r.get(9)?,
        scripts: r.get(10)?,
        created_ms: r.get(11)?,
        deleted_ms: r.get(12)?,
        slash_visible: r.get::<_, Option<i64>>(13)?.map(|v| v != 0),
    })
}

fn load(c: &Connection, id: i64) -> Result<Option<SkillRow>> {
    let sql = format!("SELECT {COLS} FROM skills WHERE id = ?1");
    Ok(c.query_row(&sql, [id], from_row).optional()?)
}

fn id_by_name(c: &Connection, name: &str, except: i64) -> Result<Option<i64>> {
    Ok(c.query_row(
        "SELECT id FROM skills WHERE name = ?1 COLLATE NOCASE AND deleted_ms IS NULL AND id != ?2",
        params![name, except],
        |r| r.get(0),
    )
    .optional()?)
}

fn is_script(path: &str) -> bool {
    path.starts_with("scripts/")
}

fn put_files(c: &Connection, id: i64, version: i64, files: &[SkillFile]) -> Result<()> {
    let mut st = c.prepare_cached(
        "INSERT INTO skill_files (skill_id, version, path, content, hash) VALUES (?1, ?2, ?3, ?4, ?5)",
    )?;
    for f in files {
        st.execute(params![id, version, f.path, f.content, f.hash])?;
    }
    Ok(())
}

fn add_version(c: &Connection, s: &NewSkill, id: i64, version: i64) -> Result<()> {
    c.execute(
        "INSERT INTO skill_versions (skill_id, version, created_ms, note) VALUES (?1, ?2, ?3, ?4)",
        params![id, version, now_ms(), s.note],
    )?;
    put_files(c, id, version, &s.files)?;
    let scripts = i64::try_from(s.files.iter().filter(|f| is_script(&f.path)).count()).unwrap_or(0);
    c.execute(
        "UPDATE skills SET name = ?2, description = ?3, version = ?4, scripts = ?5 WHERE id = ?1",
        params![id, s.name, s.description, version, scripts],
    )?;
    Ok(())
}

fn save(c: &mut Connection, s: &NewSkill) -> Result<(i64, i64)> {
    let tx = c.transaction()?;
    let existing = match s.id {
        Some(id) => load(&tx, id)?.map(|r| r.id),
        None => id_by_name(&tx, &s.name, 0)?,
    };
    let (id, version) = if let Some(id) = existing {
        if id_by_name(&tx, &s.name, id)?.is_some() {
            return Err(Error::skill("skill_name_taken", &[("name", &s.name)]));
        }
        let v: i64 = tx.query_row(
            "SELECT MAX(version) FROM skill_versions WHERE skill_id = ?1",
            [id],
            |r| r.get(0),
        )?;
        (id, v + 1)
    } else {
        tx.execute(
            "INSERT INTO skills (name, description, source, builtin_key, created_ms) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![s.name, s.description, s.source, s.builtin_key, now_ms()],
        )?;
        (tx.last_insert_rowid(), 1)
    };
    add_version(&tx, s, id, version)?;
    tx.commit()?;
    Ok((id, version))
}

impl Db {
    /// The skills in the library (`deleted` false) or the recently deleted ones.
    pub async fn skills_list(&self, deleted: bool) -> Result<Vec<SkillRow>> {
        self.read(move |c| {
            let cond = if deleted { "NOT NULL" } else { "NULL" };
            let sql = format!(
                "SELECT {COLS} FROM skills WHERE deleted_ms IS {cond} ORDER BY name COLLATE NOCASE, id"
            );
            let mut st = c.prepare(&sql)?;
            let rows = st.query_map([], from_row)?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }

    /// One skill, deleted or not.
    pub async fn skill_get(&self, id: i64) -> Result<Option<SkillRow>> {
        self.read(move |c| load(c, id)).await
    }

    /// The skill with exactly this name (ignoring case) that is not deleted.
    pub async fn skill_by_name(&self, name: &str) -> Result<Option<SkillRow>> {
        let name = name.to_owned();
        self.read(move |c| match id_by_name(c, &name, 0)? {
            Some(id) => load(c, id),
            None => Ok(None),
        })
        .await
    }

    /// Save a skill: a new one, or the next version of the one with this id or
    /// name (its switch and its Bots stay). Returns its id and the version.
    pub async fn skill_save(&self, s: NewSkill) -> Result<(i64, i64)> {
        self.write(move |c| save(c, &s)).await
    }

    /// The files of one version of a skill (the current one when `version` is `None`).
    pub async fn skill_files(&self, id: i64, version: Option<i64>) -> Result<Vec<SkillFile>> {
        self.read(move |c| {
            let v = match version {
                Some(v) => v,
                None => c.query_row("SELECT version FROM skills WHERE id = ?1", [id], |r| r.get(0))?,
            };
            let mut st = c.prepare(
                "SELECT path, content, hash FROM skill_files WHERE skill_id = ?1 AND version = ?2 ORDER BY path",
            )?;
            let rows = st.query_map(params![id, v], |r| {
                Ok(SkillFile {
                    path: r.get(0)?,
                    content: r.get(1)?,
                    hash: r.get(2)?,
                })
            })?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }

    /// One file of the current version of a skill.
    pub async fn skill_file(&self, id: i64, path: &str) -> Result<Option<SkillFile>> {
        let path = path.to_owned();
        self.read(move |c| {
            Ok(c.query_row(
                "SELECT f.path, f.content, f.hash FROM skill_files f JOIN skills s
                 ON s.id = f.skill_id AND s.version = f.version
                 WHERE f.skill_id = ?1 AND f.path = ?2",
                params![id, path],
                |r| {
                    Ok(SkillFile {
                        path: r.get(0)?,
                        content: r.get(1)?,
                        hash: r.get(2)?,
                    })
                },
            )
            .optional()?)
        })
        .await
    }

    /// Every saved version of a skill, newest first.
    pub async fn skill_versions(&self, id: i64) -> Result<Vec<SkillVersion>> {
        self.read(move |c| {
            let mut st = c.prepare(
                "SELECT version, created_ms, note FROM skill_versions WHERE skill_id = ?1 ORDER BY version DESC",
            )?;
            let rows = st.query_map([id], |r| {
                Ok(SkillVersion {
                    version: r.get(0)?,
                    created_ms: r.get(1)?,
                    note: r.get(2)?,
                })
            })?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }

    /// Turn a skill on or off. `false` when there is no such skill.
    pub async fn skill_set_enabled(&self, id: i64, on: bool) -> Result<bool> {
        self.write(move |c| {
            let n = c.execute(
                "UPDATE skills SET enabled = ?2 WHERE id = ?1",
                params![id, on],
            )?;
            Ok(n > 0)
        })
        .await
    }

    /// Explicitly show or hide a skill in the chat `/` menu. `false` when there is no such skill.
    pub async fn skill_set_slash_visible(&self, id: i64, visible: bool) -> Result<bool> {
        self.write(move |c| {
            let n = c.execute(
                "UPDATE skills SET slash_visible = ?2 WHERE id = ?1",
                params![id, visible],
            )?;
            Ok(n > 0)
        })
        .await
    }

    /// Move a skill to the recently deleted. `false` when there is no such skill.
    pub async fn skill_delete(&self, id: i64) -> Result<bool> {
        self.write(move |c| {
            let n = c.execute(
                "UPDATE skills SET deleted_ms = ?2 WHERE id = ?1 AND deleted_ms IS NULL",
                params![id, now_ms()],
            )?;
            Ok(n > 0)
        })
        .await
    }

    /// Bring a deleted skill back; refused when another skill took its name.
    pub async fn skill_undelete(&self, id: i64) -> Result<bool> {
        self.write(move |c| {
            let Some(row) = load(c, id)? else {
                return Ok(false);
            };
            if id_by_name(c, &row.name, id)?.is_some() {
                return Err(Error::skill("skill_name_taken", &[("name", &row.name)]));
            }
            c.execute("UPDATE skills SET deleted_ms = NULL WHERE id = ?1", [id])?;
            Ok(true)
        })
        .await
    }

    /// Remove the skills deleted more than [`KEEP_DELETED_MS`] before `now_ms`
    /// for good. Returns their ids (for their cache folders).
    pub async fn skills_purge(&self, now: i64) -> Result<Vec<i64>> {
        self.write(move |c| {
            let cut = now - KEEP_DELETED_MS;
            let ids: Vec<i64> = {
                let mut st = c.prepare(
                    "SELECT id FROM skills WHERE deleted_ms IS NOT NULL AND deleted_ms < ?1",
                )?;
                st.query_map([cut], |r| r.get(0))?
                    .collect::<rusqlite::Result<_>>()?
            };
            for id in &ids {
                for t in ["skill_files", "skill_versions", "skill_bots", "skill_uses"] {
                    c.execute(&format!("DELETE FROM {t} WHERE skill_id = ?1"), [id])?;
                }
                c.execute("DELETE FROM skills WHERE id = ?1", [id])?;
            }
            Ok(ids)
        })
        .await
    }
}
