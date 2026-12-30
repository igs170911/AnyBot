//! Which Bots may use which skill, how often skills were used, and which built-ins were seeded.

use rusqlite::{OptionalExtension, params};

use super::{COLS, SkillRow, from_row};
use crate::Db;
use crate::error::Result;
use crate::settings::now_ms;

/// One use of a skill by a Bot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillUse {
    /// The Bot that used it.
    pub bot_id: i64,
    /// The thread it was used in.
    pub thread_id: i64,
    /// When, milliseconds since the Unix epoch.
    pub used_ms: i64,
    /// The turn that loaded the skill, when known.
    pub turn_id: Option<i64>,
    /// The skill version loaded during that turn, when known.
    pub skill_version: Option<i64>,
    /// Settled outcome (`verified`, `done`, `failed`, `stopped`, ...), or `None` while unsettled.
    pub outcome: Option<String>,
}

impl Db {
    /// The skills a Bot is offered: on, not deleted, and (when `only_ticked`)
    /// among the ones ticked for this Bot. By name.
    pub async fn skills_of_bot(&self, bot_id: i64, only_ticked: bool) -> Result<Vec<SkillRow>> {
        self.read(move |c| {
            let tick = if only_ticked {
                " AND id IN (SELECT skill_id FROM skill_bots WHERE bot_id = ?1)"
            } else {
                " AND ?1 = ?1"
            };
            let sql = format!(
                "SELECT {COLS} FROM skills WHERE enabled = 1 AND deleted_ms IS NULL{tick} \
                 ORDER BY name COLLATE NOCASE, id"
            );
            let mut st = c.prepare(&sql)?;
            let rows = st.query_map([bot_id], from_row)?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }

    /// The ids ticked for a Bot.
    pub async fn skill_ticks_of_bot(&self, bot_id: i64) -> Result<Vec<i64>> {
        self.read(move |c| {
            let mut st =
                c.prepare("SELECT skill_id FROM skill_bots WHERE bot_id = ?1 ORDER BY skill_id")?;
            let rows = st.query_map([bot_id], |r| r.get(0))?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }

    /// The Bots that ticked a skill.
    pub async fn skill_ticks_of_skill(&self, skill_id: i64) -> Result<Vec<i64>> {
        self.read(move |c| {
            let mut st =
                c.prepare("SELECT bot_id FROM skill_bots WHERE skill_id = ?1 ORDER BY bot_id")?;
            let rows = st.query_map([skill_id], |r| r.get(0))?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }

    /// Replace the skills ticked for a Bot.
    pub async fn skill_set_ticks(&self, bot_id: i64, ids: Vec<i64>) -> Result<()> {
        self.write(move |c| {
            let tx = c.transaction()?;
            tx.execute("DELETE FROM skill_bots WHERE bot_id = ?1", [bot_id])?;
            for id in ids {
                tx.execute(
                    "INSERT OR IGNORE INTO skill_bots (bot_id, skill_id)
                     SELECT ?1, id FROM skills WHERE id = ?2",
                    params![bot_id, id],
                )?;
            }
            tx.commit()?;
            Ok(())
        })
        .await
    }

    /// Note a use: counts it, remembers the thread and adds a line to the history.
    pub async fn skill_used(&self, id: i64, bot_id: i64, thread_id: i64) -> Result<()> {
        self.skill_used_in_turn(id, bot_id, thread_id, None, None)
            .await
    }

    /// Note a use tied to `turn_id` and `skill_version` so its outcome can be settled on `turn.ended`.
    pub async fn skill_used_in_turn(
        &self,
        id: i64,
        bot_id: i64,
        thread_id: i64,
        turn_id: Option<i64>,
        skill_version: Option<i64>,
    ) -> Result<()> {
        self.write(move |c| {
            let now = now_ms();
            c.execute(
                "UPDATE skills SET uses = uses + 1, last_thread_id = ?2, last_used_ms = ?3 WHERE id = ?1",
                params![id, thread_id, now],
            )?;
            c.execute(
                "INSERT INTO skill_uses (skill_id, bot_id, thread_id, used_ms, turn_id, skill_version) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![id, bot_id, thread_id, now, turn_id, skill_version],
            )?;
            Ok(())
        })
        .await
    }

    /// Settle every unsettled skill use recorded during `(thread_id, turn_id)`.
    pub async fn skill_settle_turn(
        &self,
        thread_id: i64,
        turn_id: i64,
        outcome: &str,
    ) -> Result<usize> {
        let outcome = outcome.to_owned();
        self.write(move |c| {
            let n = c.execute(
                "UPDATE skill_uses SET outcome = ?3 \
                 WHERE thread_id = ?1 AND turn_id = ?2 AND outcome IS NULL",
                params![thread_id, turn_id, outcome],
            )?;
            Ok(n)
        })
        .await
    }

    /// The latest uses of a skill, newest first.
    pub async fn skill_use_log(&self, id: i64, limit: i64) -> Result<Vec<SkillUse>> {
        self.read(move |c| {
            let mut st = c.prepare(
                "SELECT bot_id, thread_id, used_ms, turn_id, skill_version, outcome \
                 FROM skill_uses WHERE skill_id = ?1 ORDER BY id DESC LIMIT ?2",
            )?;
            let rows = st.query_map(params![id, limit], |r| {
                Ok(SkillUse {
                    bot_id: r.get(0)?,
                    thread_id: r.get(1)?,
                    used_ms: r.get(2)?,
                    turn_id: r.get(3)?,
                    skill_version: r.get(4)?,
                    outcome: r.get(5)?,
                })
            })?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }

    /// Whether the built-in skill `key` was put in the library before.
    pub async fn skill_seeded(&self, key: &str) -> Result<bool> {
        let key = key.to_owned();
        self.read(move |c| {
            Ok(c.query_row(
                "SELECT 1 FROM skill_seeded WHERE builtin_key = ?1",
                [key],
                |_| Ok(()),
            )
            .optional()?
            .is_some())
        })
        .await
    }

    /// Remember that the built-in skill `key` was put in the library.
    pub async fn skill_mark_seeded(&self, key: &str) -> Result<()> {
        let key = key.to_owned();
        self.write(move |c| {
            c.execute(
                "INSERT OR IGNORE INTO skill_seeded (builtin_key) VALUES (?1)",
                [key],
            )?;
            Ok(())
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use crate::test_support::temp_dir;
    use crate::{Db, NewSkill, SkillFile};

    fn skill(name: &str) -> NewSkill {
        NewSkill {
            id: None,
            name: name.into(),
            description: String::new(),
            source: "manual".into(),
            builtin_key: None,
            note: String::new(),
            files: vec![SkillFile::new("SKILL.md", b"x".to_vec())],
        }
    }

    #[tokio::test]
    async fn offered_skills_follow_the_switch_and_the_ticks() {
        let db = Db::open(&temp_dir("skills-offer")).unwrap();
        let (a, _) = db.skill_save(skill("a")).await.unwrap();
        let (b, _) = db.skill_save(skill("b")).await.unwrap();
        db.skill_set_enabled(b, false).await.unwrap();
        assert_eq!(db.skills_of_bot(1, false).await.unwrap().len(), 1);
        assert!(db.skills_of_bot(1, true).await.unwrap().is_empty());
        db.skill_set_ticks(1, vec![a, b]).await.unwrap();
        let ticked = db.skills_of_bot(1, true).await.unwrap();
        assert_eq!(ticked.iter().map(|s| s.id).collect::<Vec<_>>(), [a]);
    }

    #[tokio::test]
    async fn uses_are_counted_and_seeding_is_remembered() {
        let db = Db::open(&temp_dir("skills-uses")).unwrap();
        let (a, _) = db.skill_save(skill("a")).await.unwrap();
        db.skill_used(a, 1, 9).await.unwrap();
        db.skill_used(a, 1, 10).await.unwrap();
        let row = db.skill_get(a).await.unwrap().unwrap();
        assert_eq!((row.uses, row.last_thread_id), (2, Some(10)));
        assert_eq!(db.skill_use_log(a, 5).await.unwrap()[0].thread_id, 10);
        assert!(!db.skill_seeded("pdf").await.unwrap());
        db.skill_mark_seeded("pdf").await.unwrap();
        assert!(db.skill_seeded("pdf").await.unwrap());
    }
}
