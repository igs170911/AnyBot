//! The skills page is not per Bot, so 「trust this skill」 adds its rules to
//! every Bot and to the template new Bots start from (FR-skill-16, FR-skill-17).

use std::path::Path;

use anybot_store::{Db, GATE_TEMPLATE, GateRule, NewGateRule};

use super::{Made, add_new, allowed_tools, script_rules, tool_rules};
use crate::cache;
use crate::error::Result;

/// How many of a skill's scripts are trusted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Status {
    /// Scripts that can be trusted (a `.py`, `.sh` or `.js` under `scripts/`).
    pub total: usize,
    /// Of those, the ones every new Bot is allowed to run.
    pub trusted: usize,
}

async fn everyone(db: &Db) -> Result<Vec<i64>> {
    let mut ids = vec![GATE_TEMPLATE];
    ids.extend(db.list_bots(false).await?.into_iter().map(|b| b.id));
    Ok(ids)
}

async fn add_everywhere(db: &Db, rules: &[NewGateRule]) -> Result<Vec<GateRule>> {
    let mut added: Vec<GateRule> = Vec::new();
    for bot in everyone(db).await? {
        for r in add_new(db, bot, rules.to_vec()).await? {
            let same = |a: &GateRule| {
                (&a.category, &a.action, &a.target) == (&r.category, &r.action, &r.target)
            };
            if !added.iter().any(same) {
                added.push(r);
            }
        }
    }
    Ok(added)
}

async fn script_paths(db: &Db, id: i64) -> Result<Vec<String>> {
    Ok(db
        .skill_files(id, None)
        .await?
        .into_iter()
        .map(|f| f.path)
        .filter(|p| p.starts_with("scripts/"))
        .collect())
}

/// 「Trust this skill's scripts」 for every Bot; `None` when there is no such skill.
pub async fn trust_scripts_everywhere(db: &Db, data: &Path, id: i64) -> Result<Option<Made>> {
    let Some(skill) = db.skill_get(id).await? else {
        return Ok(None);
    };
    let (dir, _) = cache::ensure(db, data, id).await?;
    let rules = script_rules(&dir, &skill.name, &script_paths(db, id).await?);
    Ok(Some(Made {
        rules: add_everywhere(db, &rules).await?,
        skipped: Vec::new(),
    }))
}

/// 「Add rules like this」 for every Bot.
pub async fn trust_tools_everywhere(db: &Db, id: i64) -> Result<Option<Made>> {
    let Some(skill) = db.skill_get(id).await? else {
        return Ok(None);
    };
    let (rules, skipped) = tool_rules(&skill.name, &allowed_tools(db, id).await?);
    Ok(Some(Made {
        rules: add_everywhere(db, &rules).await?,
        skipped,
    }))
}

/// How many scripts of the current version are already trusted. A new version
/// with more scripts shows fewer trusted than total: press the button again.
pub async fn status(db: &Db, data: &Path, id: i64) -> Result<Option<Status>> {
    let Some(skill) = db.skill_get(id).await? else {
        return Ok(None);
    };
    let dir = cache::folder(data, id);
    let wanted: Vec<NewGateRule> = script_rules(&dir, &skill.name, &script_paths(db, id).await?)
        .into_iter()
        .filter(|r| r.category == "command")
        .collect();
    let have = db.gate_rules(GATE_TEMPLATE).await?;
    let trusted = wanted
        .iter()
        .filter(|w| {
            have.iter()
                .any(|h| h.target == w.target && h.category == w.category && h.result == "allow")
        })
        .count();
    Ok(Some(Status {
        total: wanted.len(),
        trusted,
    }))
}

#[cfg(test)]
mod tests {
    use anybot_store::NewSkill;

    use super::*;
    use crate::pack::{Incoming, pack};

    async fn skill(db: &Db, scripts: &[&str]) -> i64 {
        let mut files = vec![Incoming::new(
            "SKILL.md",
            "---\nname: a\ndescription: d\n---\nx",
        )];
        files.extend(
            scripts
                .iter()
                .map(|s| Incoming::new(format!("scripts/{s}"), "1")),
        );
        let p = pack(files).unwrap();
        db.skill_save(NewSkill {
            id: None,
            name: "a".into(),
            description: "d".into(),
            source: "manual".into(),
            builtin_key: None,
            note: String::new(),
            files: p.files,
        })
        .await
        .unwrap()
        .0
    }

    // FR-skill-16
    #[tokio::test]
    async fn one_press_allows_every_bot_and_the_template() {
        let db = anybot_tools::test_support::temp_db("trust-everywhere");
        let data = std::env::temp_dir().join("anybot-trust-everywhere");
        let bot = db
            .create_bot(anybot_store::NewBot {
                name: "甲".into(),
                description: String::new(),
                instructions: String::new(),
                face: anybot_core::face_from_name("甲"),
                pinned: true,
                sort: None,
                group_id: None,
            })
            .await
            .unwrap()
            .id;
        let id = skill(&db, &["run.py"]).await;
        assert_eq!(
            status(&db, &data, id).await.unwrap(),
            Some(Status {
                total: 1,
                trusted: 0
            })
        );
        let made = trust_scripts_everywhere(&db, &data, id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(made.rules.len(), 2, "the folder read and the script, once");
        assert!(
            db.gate_rules(bot)
                .await
                .unwrap()
                .iter()
                .any(|r| r.note == "skill-trust:a")
        );
        assert_eq!(
            status(&db, &data, id).await.unwrap(),
            Some(Status {
                total: 1,
                trusted: 1
            })
        );
        let again = trust_scripts_everywhere(&db, &data, id)
            .await
            .unwrap()
            .unwrap();
        assert!(again.rules.is_empty());
        assert_eq!(
            trust_scripts_everywhere(&db, &data, 99)
                .await
                .unwrap()
                .map(|m| m.rules.len()),
            None
        );
    }

    // FR-skill-16
    #[tokio::test]
    async fn a_script_added_by_an_update_needs_another_press() {
        let db = anybot_tools::test_support::temp_db("trust-update");
        let data = std::env::temp_dir().join("anybot-trust-update");
        let id = skill(&db, &["run.py"]).await;
        trust_scripts_everywhere(&db, &data, id).await.unwrap();
        let p = pack(vec![
            Incoming::new("SKILL.md", "---\nname: a\ndescription: d\n---\nx"),
            Incoming::new("scripts/run.py", "1"),
            Incoming::new("scripts/more.sh", "2"),
        ])
        .unwrap();
        db.skill_save(NewSkill {
            id: Some(id),
            name: "a".into(),
            description: "d".into(),
            source: "manual".into(),
            builtin_key: None,
            note: "update".into(),
            files: p.files,
        })
        .await
        .unwrap();
        assert_eq!(
            status(&db, &data, id).await.unwrap(),
            Some(Status {
                total: 2,
                trusted: 1
            })
        );
    }

    // FR-skill-17
    #[tokio::test]
    async fn allowed_tools_become_rules_for_everyone() {
        let db = anybot_tools::test_support::temp_db("trust-tools");
        let p = pack(vec![Incoming::new(
            "SKILL.md",
            "---\nname: t\ndescription: d\nallowed-tools: Bash(frobnicate:*), Read\n---\nx",
        )])
        .unwrap();
        let id = db
            .skill_save(NewSkill {
                id: None,
                name: "t".into(),
                description: "d".into(),
                source: "manual".into(),
                builtin_key: None,
                note: String::new(),
                files: p.files,
            })
            .await
            .unwrap()
            .0;
        let made = trust_tools_everywhere(&db, id).await.unwrap().unwrap();
        assert_eq!((made.rules.len(), made.skipped.len()), (1, 1));
    }
}
