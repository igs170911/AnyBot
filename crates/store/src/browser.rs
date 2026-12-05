//! Browser profiles and which Bots may use them (FR-br-2).

use rusqlite::{Connection, OptionalExtension, params};

use crate::Db;
use crate::error::{Error, Result};
use crate::settings::now_ms;

/// Longest profile name, in characters.
const MAX_NAME: usize = 60;

/// One browser profile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrowserProfile {
    /// Row id; the profile's folder is named after it.
    pub id: i64,
    /// What the person calls it.
    pub name: String,
    /// Creation time, milliseconds since the Unix epoch.
    pub created_ms: i64,
}

/// A profile and the Bots it is given to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileUse {
    /// The profile.
    pub profile: BrowserProfile,
    /// Bots that may use it, by id.
    pub bots: Vec<i64>,
}

fn profile_of(r: &rusqlite::Row<'_>) -> rusqlite::Result<BrowserProfile> {
    Ok(BrowserProfile {
        id: r.get(0)?,
        name: r.get(1)?,
        created_ms: r.get(2)?,
    })
}

fn insert_profile(c: &Connection, name: &str) -> Result<BrowserProfile> {
    let created_ms = now_ms();
    c.execute(
        "INSERT INTO browser_profiles (name, created_ms) VALUES (?1, ?2)",
        params![name, created_ms],
    )?;
    Ok(BrowserProfile {
        id: c.last_insert_rowid(),
        name: name.to_owned(),
        created_ms,
    })
}

fn clean_name(name: &str) -> Result<String> {
    let n = name.trim();
    if n.is_empty() || n.chars().count() > MAX_NAME {
        return Err(Error::BadBotText("bad_browser_profile"));
    }
    Ok(n.to_owned())
}

impl Db {
    /// Every profile, oldest first, with the Bots that may use it.
    pub async fn browser_profile_uses(&self) -> Result<Vec<ProfileUse>> {
        self.read(|c| {
            let mut st =
                c.prepare("SELECT id, name, created_ms FROM browser_profiles ORDER BY id")?;
            let profiles = st
                .query_map([], profile_of)?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            let mut st =
                c.prepare("SELECT profile_id, bot_id FROM bot_browser_profiles ORDER BY bot_id")?;
            let links = st
                .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(profiles
                .into_iter()
                .map(|profile| {
                    let bots = links
                        .iter()
                        .filter(|(p, _)| *p == profile.id)
                        .map(|(_, b)| *b)
                        .collect();
                    ProfileUse { profile, bots }
                })
                .collect())
        })
        .await
    }

    /// Add a profile nobody uses yet.
    pub async fn create_browser_profile(&self, name: &str) -> Result<BrowserProfile> {
        let name = clean_name(name)?;
        self.write(move |c| insert_profile(c, &name)).await
    }

    /// Give a profile to exactly these Bots (the rest lose it). A Bot that
    /// gets its first profile this way has it as its default. Returns false
    /// when the profile does not exist.
    pub async fn set_browser_profile_bots(&self, profile_id: i64, bots: Vec<i64>) -> Result<bool> {
        self.write(move |c| {
            let tx = c.unchecked_transaction()?;
            let exists = tx
                .query_row(
                    "SELECT 1 FROM browser_profiles WHERE id = ?1",
                    [profile_id],
                    |_| Ok(()),
                )
                .optional()?
                .is_some();
            if !exists {
                return Ok(false);
            }
            tx.execute(
                "DELETE FROM bot_browser_profiles WHERE profile_id = ?1",
                [profile_id],
            )?;
            for bot in bots {
                let first: bool = tx.query_row(
                    "SELECT COUNT(*) = 0 FROM bot_browser_profiles WHERE bot_id = ?1",
                    [bot],
                    |r| r.get(0),
                )?;
                tx.execute(
                    "INSERT OR IGNORE INTO bot_browser_profiles (bot_id, profile_id, is_default)
                     VALUES (?1, ?2, ?3)",
                    params![bot, profile_id, first],
                )?;
            }
            // a Bot that lost its default gets another of its profiles as default
            tx.execute(
                "UPDATE bot_browser_profiles SET is_default = 1
                 WHERE rowid IN (
                   SELECT MIN(rowid) FROM bot_browser_profiles GROUP BY bot_id
                   HAVING SUM(is_default) = 0)",
                [],
            )?;
            tx.commit()?;
            Ok(true)
        })
        .await
    }

    /// The profiles a Bot may use, its default first.
    pub async fn bot_browser_profiles(&self, bot_id: i64) -> Result<Vec<BrowserProfile>> {
        self.read(move |c| bot_profiles(c, bot_id)).await
    }

    /// The profile a Bot uses unless it names another. A Bot that has none
    /// gets one of its own, named `name`, the first time it is asked.
    pub async fn default_browser_profile(&self, bot_id: i64, name: &str) -> Result<BrowserProfile> {
        let name = clean_name(name).unwrap_or_else(|_| format!("Bot {bot_id}"));
        self.write(move |c| {
            if let Some(p) = bot_profiles(c, bot_id)?.into_iter().next() {
                return Ok(p);
            }
            let tx = c.unchecked_transaction()?;
            let p = insert_profile(&tx, &name)?;
            tx.execute(
                "INSERT INTO bot_browser_profiles (bot_id, profile_id, is_default) VALUES (?1, ?2, 1)",
                params![bot_id, p.id],
            )?;
            tx.commit()?;
            Ok(p)
        })
        .await
    }
}

impl Db {
    /// Delete the profiles only `bot_id` uses (a Bot that is deleted takes its logins with it,
    /// #532); the ones other Bots use too stay. The ids of the deleted ones, for their folders.
    pub async fn delete_own_browser_profiles(&self, bot_id: i64) -> Result<Vec<i64>> {
        self.write(move |c| {
            let tx = c.unchecked_transaction()?;
            let ids: Vec<i64> = {
                let mut st = tx.prepare(
                    "SELECT profile_id FROM bot_browser_profiles WHERE bot_id = ?1
                     AND profile_id NOT IN
                       (SELECT profile_id FROM bot_browser_profiles WHERE bot_id <> ?1)
                     ORDER BY profile_id",
                )?;
                st.query_map([bot_id], |r| r.get(0))?
                    .collect::<rusqlite::Result<_>>()?
            };
            for id in &ids {
                tx.execute(
                    "DELETE FROM bot_browser_profiles WHERE profile_id = ?1",
                    [id],
                )?;
                tx.execute("DELETE FROM browser_profiles WHERE id = ?1", [id])?;
            }
            tx.execute(
                "DELETE FROM bot_browser_profiles WHERE bot_id = ?1",
                [bot_id],
            )?;
            tx.commit()?;
            Ok(ids)
        })
        .await
    }
}

impl Db {
    /// The Bots that have a browser profile (on a hand, the host's Bots that used its browser).
    pub async fn browser_profile_bots(&self) -> Result<Vec<i64>> {
        self.read(|c| {
            let mut st =
                c.prepare("SELECT DISTINCT bot_id FROM bot_browser_profiles ORDER BY bot_id")?;
            let ids = st
                .query_map([], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            Ok(ids)
        })
        .await
    }
}

fn bot_profiles(c: &Connection, bot_id: i64) -> Result<Vec<BrowserProfile>> {
    let mut st = c.prepare(
        "SELECT p.id, p.name, p.created_ms FROM browser_profiles p
         JOIN bot_browser_profiles b ON b.profile_id = p.id
         WHERE b.bot_id = ?1 ORDER BY b.is_default DESC, p.id",
    )?;
    Ok(st
        .query_map([bot_id], profile_of)?
        .collect::<rusqlite::Result<Vec<_>>>()?)
}

#[cfg(test)]
#[path = "browser_tests.rs"]
mod tests;
