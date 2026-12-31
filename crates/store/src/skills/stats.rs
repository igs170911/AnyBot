//! Deterministic skill quality statistics aggregated from settled `skill_uses` rows (`INV-evo-3`).

use std::collections::HashMap;

use anybot_core::evolution::{SkillOutcomeKind, classify_skill_outcome, skill_needs_attention};
use rusqlite::{Connection, OptionalExtension};

use crate::Db;
use crate::error::Result;

/// Aggregated settled outcomes for one skill across all versions and its current version.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct SkillStats {
    /// Settled turns classified as `Ok` across all versions.
    pub ok: i64,
    /// Settled turns classified as `Failed` across all versions.
    pub failed: i64,
    /// Settled turns classified as `Stopped` across all versions.
    pub stopped: i64,
    /// Settled `Ok` turns on the skill's current version.
    pub current_ok: i64,
    /// Settled `Failed` turns on the skill's current version.
    pub current_failed: i64,
    /// Most recent consecutive `Failed` turns on the skill's current version (ignoring `Stopped`).
    pub fail_streak: i64,
}

impl SkillStats {
    /// Whether the current version has reached the consecutive-failure warning threshold.
    #[must_use]
    pub fn needs_attention(&self) -> bool {
        skill_needs_attention(self.fail_streak)
    }
}

/// Fold rows ordered newest-first (`id DESC`) for a skill whose current version is `current_ver`.
fn fold_rows(current_ver: i64, rows: &[(Option<i64>, String)]) -> SkillStats {
    let mut s = SkillStats::default();
    let mut streak_open = true;
    for (ver, outcome) in rows {
        let on_current = *ver == Some(current_ver);
        match classify_skill_outcome(outcome) {
            SkillOutcomeKind::Ok => {
                s.ok += 1;
                if on_current {
                    s.current_ok += 1;
                    streak_open = false;
                }
            }
            SkillOutcomeKind::Failed => {
                s.failed += 1;
                if on_current {
                    s.current_failed += 1;
                    if streak_open {
                        s.fail_streak += 1;
                    }
                }
            }
            SkillOutcomeKind::Stopped => {
                s.stopped += 1;
            }
        }
    }
    s
}

fn stats_for_one(c: &Connection, skill_id: i64) -> rusqlite::Result<SkillStats> {
    let Some(current_ver) = c
        .query_row(
            "SELECT version FROM skills WHERE id = ?1",
            [skill_id],
            |r| r.get::<_, i64>(0),
        )
        .optional()?
    else {
        return Ok(SkillStats::default());
    };
    let mut st = c.prepare(
        "SELECT skill_version, outcome FROM skill_uses \
         WHERE skill_id = ?1 AND outcome IS NOT NULL ORDER BY id DESC",
    )?;
    let rows: Vec<(Option<i64>, String)> = st
        .query_map([skill_id], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(fold_rows(current_ver, &rows))
}

impl Db {
    /// Quality statistics for one skill.
    pub async fn skill_stats(&self, skill_id: i64) -> Result<SkillStats> {
        self.read(move |c| Ok(stats_for_one(c, skill_id)?)).await
    }

    /// Quality statistics for every skill that has at least one settled use.
    pub async fn skill_stats_all(&self) -> Result<HashMap<i64, SkillStats>> {
        self.read(|c| {
            let mut versions: HashMap<i64, i64> = HashMap::new();
            let mut vst = c.prepare("SELECT id, version FROM skills")?;
            for row in vst.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))? {
                let (id, ver) = row?;
                versions.insert(id, ver);
            }
            let mut grouped: HashMap<i64, Vec<(Option<i64>, String)>> = HashMap::new();
            let mut st = c.prepare(
                "SELECT skill_id, skill_version, outcome FROM skill_uses \
                 WHERE outcome IS NOT NULL ORDER BY id DESC",
            )?;
            for row in st.query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, Option<i64>>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })? {
                let (sid, ver, outcome) = row?;
                grouped.entry(sid).or_default().push((ver, outcome));
            }
            let out = grouped
                .into_iter()
                .filter_map(|(sid, rows)| {
                    let ver = *versions.get(&sid)?;
                    Some((sid, fold_rows(ver, &rows)))
                })
                .collect();
            Ok(out)
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;
    use crate::test_support::temp_dir;
    use crate::{Db, NewSkill, SkillFile};

    fn skill(id: Option<i64>, name: &str, body: &[u8]) -> NewSkill {
        NewSkill {
            id,
            name: name.into(),
            description: String::new(),
            source: "bot".into(),
            builtin_key: None,
            note: String::new(),
            files: vec![SkillFile::new("SKILL.md", body.to_vec())],
        }
    }

    // INV-evo-3
    #[tokio::test]
    async fn settle_turn_tracks_outcomes_and_resets_fail_streak_on_new_version() {
        let db = Db::open(&temp_dir("skill-stats")).unwrap();
        let (sid, v1) = db.skill_save(skill(None, "deploy", b"v1")).await.unwrap();
        assert_eq!(v1, 1);

        // 3 consecutive failures + 1 user stop on v1 -> streak is 3 (needs_attention)
        for turn in 1..=3 {
            db.skill_used_in_turn(sid, 1, 10, Some(turn), Some(1))
                .await
                .unwrap();
            assert_eq!(db.skill_settle_turn(10, turn, "failed").await.unwrap(), 1);
        }
        // Re-settling the same turn is idempotent and does not overwrite outcome
        assert_eq!(db.skill_settle_turn(10, 3, "verified").await.unwrap(), 0);
        // User stop does not break or increment the failure streak
        db.skill_used_in_turn(sid, 1, 10, Some(4), Some(1))
            .await
            .unwrap();
        db.skill_settle_turn(10, 4, "stopped").await.unwrap();
        // Unsettled row is ignored in stats
        db.skill_used_in_turn(sid, 1, 10, Some(5), Some(1))
            .await
            .unwrap();

        let st = db.skill_stats(sid).await.unwrap();
        assert_eq!(
            (
                st.ok,
                st.failed,
                st.stopped,
                st.fail_streak,
                st.needs_attention()
            ),
            (0, 3, 1, 3, true)
        );

        // Saving v2 resets current-version counters and fail_streak while keeping totals
        let (_, v2) = db
            .skill_save(skill(Some(sid), "deploy", b"v2"))
            .await
            .unwrap();
        assert_eq!(v2, 2);
        let st2 = db.skill_stats(sid).await.unwrap();
        assert_eq!(
            (
                st2.failed,
                st2.current_failed,
                st2.fail_streak,
                st2.needs_attention()
            ),
            (3, 0, 0, false)
        );
        let all = db.skill_stats_all().await.unwrap();
        assert_eq!(all.get(&sid), Some(&st2));
    }

    // INV-evo-3
    proptest! {
        #[test]
        fn fail_streak_only_counts_newest_current_version_failures_before_first_ok(
            outcomes in prop::collection::vec(
                (1i64..=3, prop_oneof![Just("verified"), Just("done"), Just("failed"), Just("blocked"), Just("stopped")]),
                0..40,
            ),
            current_ver in 1i64..=3,
        ) {
            let rows: Vec<(Option<i64>, String)> = outcomes
                .into_iter()
                .map(|(v, o)| (Some(v), o.to_owned()))
                .collect();
            let stats = fold_rows(current_ver, &rows);
            let expected_streak = rows
                .iter()
                .filter(|(v, o)| *v == Some(current_ver) && classify_skill_outcome(o) != SkillOutcomeKind::Stopped)
                .take_while(|(_, o)| classify_skill_outcome(o) == SkillOutcomeKind::Failed)
                .count() as i64;
            prop_assert_eq!(stats.fail_streak, expected_streak);
            prop_assert!(stats.fail_streak <= stats.current_failed);
            prop_assert!(stats.current_failed <= stats.failed);
            prop_assert!(stats.current_ok <= stats.ok);
        }
    }
}
