//! The thirteen skills that come with AnyBot (FR-skill-7): compiled into the
//! binary and put in the library once, the first time AnyBot starts. One that
//! was deleted does not come back.

use std::collections::BTreeMap;

use anybot_store::{Db, MarketRow, NewSkill};
use rust_embed::RustEmbed;

use crate::error::Result;
use crate::pack::{Incoming, pack};

#[derive(RustEmbed)]
#[folder = "builtin/"]
struct Assets;

/// The keys of the built-in skills, in the order they are put in the library.
pub const KEYS: [&str; 13] = [
    "pdf",
    "xlsx",
    "docx",
    "pptx",
    "web-design",
    "deep-research",
    "browser-automation",
    "skill-creator",
    "bot-designer",
    "plan",
    "goal",
    "check",
    "review",
];

/// Built-in skills a Bot is offered only with a setting on: designing Bots needs the
/// `anybot` tool, so a Bot that cannot make Bots is not shown how.
pub const NEEDS_SETTING: [(&str, &str); 1] = [("bot-designer", "bot.tools.manage")];

/// Built-in skills that are in the market but are not put in the library on the first start.
pub const OPTIONAL_KEYS: [&str; 3] = ["news-digest", "daily-checkin", "report-capture"];

/// The files of the built-in skill `key`.
pub(crate) fn files_of(key: &str) -> Vec<Incoming> {
    let prefix = format!("{key}/");
    let by_path: BTreeMap<String, Vec<u8>> = Assets::iter()
        .filter_map(|p| {
            let rel = p.strip_prefix(&prefix)?.to_owned();
            Some((rel, Assets::get(&p)?.data.into_owned()))
        })
        .collect();
    by_path
        .into_iter()
        .map(|(path, content)| Incoming::new(path, content))
        .collect()
}

/// The built-in skills that are not put in the library by themselves are listed in the market.
async fn add_optional_to_market(db: &Db) -> Result<()> {
    for (i, key) in OPTIONAL_KEYS.iter().enumerate() {
        let packed = pack(files_of(key))?;
        let row = MarketRow {
            key: (*key).to_owned(),
            name: packed.meta.name,
            description: packed.meta.description,
            kind: "builtin".to_owned(),
            reference: (*key).to_owned(),
            latest_hash: String::new(),
            checked_ms: None,
        };
        db.market_put(
            row,
            i64::try_from(KEYS.len()).unwrap_or(0) + i64::try_from(i).unwrap_or(0),
        )
        .await?;
    }
    Ok(())
}

/// Put the built-in skills that were never put in the library there. Returns
/// how many were added. A skill the user already made with the same name is left alone.
pub async fn seed(db: &Db) -> Result<usize> {
    let mut added = 0;
    for key in KEYS {
        if db.skill_seeded(key).await? {
            refresh(db, key).await?;
            continue;
        }
        let packed = pack(files_of(key))?;
        if db.skill_by_name(&packed.meta.name).await?.is_none() {
            db.skill_save(NewSkill {
                id: None,
                name: packed.meta.name,
                description: packed.meta.description,
                source: "builtin".into(),
                builtin_key: Some(key.to_owned()),
                note: "builtin".into(),
                files: packed.files,
            })
            .await?;
            added += 1;
        }
        db.skill_mark_seeded(key).await?;
    }
    add_optional_to_market(db).await?;
    Ok(added)
}

/// A built-in skill nobody changed follows the copy in this build: when its
/// files differ, the new text becomes its next version. One the user edited
/// (its current version is not a built-in one) is left alone.
async fn refresh(db: &Db, key: &str) -> Result<()> {
    let Some(row) = db
        .skills_list(false)
        .await?
        .into_iter()
        .find(|s| s.builtin_key.as_deref() == Some(key))
    else {
        return Ok(());
    };
    let ours = db
        .skill_versions(row.id)
        .await?
        .first()
        .is_some_and(|v| v.note == "builtin");
    if !ours {
        return Ok(());
    }
    let packed = pack(files_of(key))?;
    let hashes = |f: &[anybot_store::SkillFile]| {
        let mut h: Vec<(String, String)> =
            f.iter().map(|f| (f.path.clone(), f.hash.clone())).collect();
        h.sort();
        h
    };
    if hashes(&db.skill_files(row.id, None).await?) == hashes(&packed.files) {
        return Ok(());
    }
    db.skill_save(NewSkill {
        id: Some(row.id),
        name: packed.meta.name,
        description: packed.meta.description,
        source: "builtin".into(),
        builtin_key: Some(key.to_owned()),
        note: "builtin".into(),
        files: packed.files,
    })
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_built_in_skill_is_a_valid_pack() {
        for key in KEYS {
            let p = pack(files_of(key)).unwrap_or_else(|e| panic!("{key}: {e}"));
            assert_eq!(p.meta.name, key);
        }
        assert!(
            pack(files_of("pdf"))
                .unwrap()
                .files
                .iter()
                .any(|f| f.path == "scripts/pdf_tool.py")
        );
    }

    // the research skills tell the Bot to search first, never guess an address, and ask a person only when it must
    #[test]
    fn the_research_skills_say_search_first_and_do_not_guess_addresses() {
        // a login or a captcha in the browser is handed over with its tab, not asked about (#696)
        for (name, person) in [
            ("deep-research", "ask_user"),
            ("browser-automation", "hand_over_computer"),
        ] {
            let path = format!("{}/builtin/{name}/SKILL.md", env!("CARGO_MANIFEST_DIR"));
            let text = std::fs::read_to_string(path).unwrap();
            for word in ["web_search", "web.archive.org", person] {
                assert!(text.contains(word), "{name}: {word}");
            }
        }
        let path = format!(
            "{}/builtin/browser-automation/SKILL.md",
            env!("CARGO_MANIFEST_DIR")
        );
        let text = std::fs::read_to_string(path).unwrap();
        assert!(
            !text.contains("ask_user"),
            "captcha goes to hand_over_computer"
        );
        assert!(text.contains("where: \"browser\"") && text.contains("profile"));
    }

    #[test]
    fn plan_goal_and_check_are_manual_built_ins() {
        for name in ["plan", "goal", "check", "review"] {
            let p = pack(files_of(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(p.meta.name, name);
            assert!(p.meta.manual, "{name}");
            assert!(KEYS.contains(&name));
        }
        let read = |name: &str| {
            std::fs::read_to_string(format!(
                "{}/builtin/{name}/SKILL.md",
                env!("CARGO_MANIFEST_DIR")
            ))
            .unwrap()
        };
        // the marks and messages the engine reads (crates/agent/src/goal_words.rs) are written as it reads them
        let goal = read("goal");
        assert!(
            goal.contains("- [ ] 目標：")
                && goal.contains("- [ ] 驗收：")
                && goal.contains("不做：")
        );
        assert!(goal.contains("work_notes"));
        let plan = read("plan");
        assert!(plan.contains("- [ ] 計畫目標：") && plan.contains("- [ ] 驗收："));
        assert!(plan.contains("send=\"照這個計畫做\"") && plan.contains("'計畫要改：'"));
        assert!(read("check").contains("驗收"));
        let review = read("review");
        assert!(review.contains("read_changes") && review.contains("mark_change"));
        let designer = read("bot-designer");
        assert!(designer.contains("- [ ] 目標：") && designer.contains("- [ ] 驗收："));
    }

    // FR-skill-7
    #[tokio::test]
    async fn the_first_start_adds_thirteen_and_a_deleted_one_stays_deleted() {
        let db = anybot_tools::test_support::temp_db("skills-seed");
        assert_eq!(seed(&db).await.unwrap(), 13);
        let all = db.skills_list(false).await.unwrap();
        assert_eq!(all.len(), 13);
        assert!(all.iter().all(|s| s.source == "builtin" && s.enabled));
        let pdf = db.skill_by_name("pdf").await.unwrap().unwrap();
        db.skill_delete(pdf.id).await.unwrap();
        assert_eq!(seed(&db).await.unwrap(), 0);
        assert!(db.skill_by_name("pdf").await.unwrap().is_none());
        assert_eq!(db.skills_list(false).await.unwrap().len(), 12);
    }

    // FR-skill-7, FR-skill-8
    #[tokio::test]
    async fn the_other_three_are_in_the_market_but_not_in_the_library() {
        let db = anybot_tools::test_support::temp_db("skills-optional");
        seed(&db).await.unwrap();
        assert!(db.skill_by_name("每日打卡").await.unwrap().is_none());
        let market = db.market_list().await.unwrap();
        let builtin = market.iter().filter(|m| m.kind == "builtin").count();
        assert_eq!(builtin, 11);
        for key in OPTIONAL_KEYS {
            assert!(pack(files_of(key)).is_ok(), "{key}");
            assert!(
                market
                    .iter()
                    .any(|m| m.key == key && !m.description.is_empty())
            );
        }
        assert_eq!(seed(&db).await.unwrap(), 0);
        assert_eq!(db.market_list().await.unwrap().len(), market.len());
    }

    #[tokio::test]
    async fn a_skill_of_the_same_name_is_not_overwritten() {
        let db = anybot_tools::test_support::temp_db("skills-seed-own");
        let mine = pack(vec![Incoming::new(
            "SKILL.md",
            "---\nname: pdf\ndescription: mine\n---\n",
        )])
        .unwrap();
        db.skill_save(NewSkill {
            id: None,
            name: "pdf".into(),
            description: mine.meta.description,
            source: "manual".into(),
            builtin_key: None,
            note: String::new(),
            files: mine.files,
        })
        .await
        .unwrap();
        assert_eq!(seed(&db).await.unwrap(), 12);
        assert_eq!(
            db.skill_by_name("pdf").await.unwrap().unwrap().description,
            "mine"
        );
    }

    fn old_text(note: &str, id: i64) -> NewSkill {
        let old = pack(vec![Incoming::new(
            "SKILL.md",
            "---\nname: browser-automation\ndescription: old\n---\nuse browser_open\n",
        )])
        .unwrap();
        NewSkill {
            id: Some(id),
            name: "browser-automation".into(),
            description: old.meta.description,
            source: "builtin".into(),
            builtin_key: Some("browser-automation".into()),
            note: note.into(),
            files: old.files,
        }
    }

    // a built-in skill nobody edited follows the build's copy; an edited one stays
    #[tokio::test]
    async fn an_unchanged_built_in_skill_gets_the_new_text_and_an_edited_one_stays() {
        let db = anybot_tools::test_support::temp_db("skills-refresh");
        seed(&db).await.unwrap();
        let id = db
            .skill_by_name("browser-automation")
            .await
            .unwrap()
            .unwrap()
            .id;
        db.skill_save(old_text("builtin", id)).await.unwrap();
        seed(&db).await.unwrap();
        let now = db.skill_get(id).await.unwrap().unwrap();
        assert_ne!(now.description, "old");
        assert_eq!(now.version, 3);
        seed(&db).await.unwrap();
        assert_eq!(db.skill_get(id).await.unwrap().unwrap().version, 3);

        db.skill_save(old_text("edited by the user", id))
            .await
            .unwrap();
        seed(&db).await.unwrap();
        assert_eq!(db.skill_get(id).await.unwrap().unwrap().description, "old");
    }
}
