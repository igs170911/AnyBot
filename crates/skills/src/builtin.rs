//! The eight skills that come with AnyBot (FR-skill-7): compiled into the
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
pub const KEYS: [&str; 8] = [
    "pdf",
    "xlsx",
    "docx",
    "pptx",
    "web-design",
    "deep-research",
    "browser-automation",
    "skill-creator",
];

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
        db.market_put(row, 9 + i64::try_from(i).unwrap_or(0))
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

    // FR-skill-7
    #[tokio::test]
    async fn the_first_start_adds_eight_and_a_deleted_one_stays_deleted() {
        let db = anybot_tools::test_support::temp_db("skills-seed");
        assert_eq!(seed(&db).await.unwrap(), 8);
        let all = db.skills_list(false).await.unwrap();
        assert_eq!(all.len(), 8);
        assert!(all.iter().all(|s| s.source == "builtin" && s.enabled));
        let pdf = db.skill_by_name("pdf").await.unwrap().unwrap();
        db.skill_delete(pdf.id).await.unwrap();
        assert_eq!(seed(&db).await.unwrap(), 0);
        assert!(db.skill_by_name("pdf").await.unwrap().is_none());
        assert_eq!(db.skills_list(false).await.unwrap().len(), 7);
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
        assert_eq!(seed(&db).await.unwrap(), 7);
        assert_eq!(
            db.skill_by_name("pdf").await.unwrap().unwrap().description,
            "mine"
        );
    }
}
