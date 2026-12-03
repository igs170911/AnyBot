//! Tests of the skill library storage.

use super::*;
use crate::test_support::temp_dir;

fn skill(name: &str, body: &str) -> NewSkill {
    NewSkill {
        id: None,
        name: name.into(),
        description: format!("about {name}"),
        source: "manual".into(),
        builtin_key: None,
        note: "edit".into(),
        files: vec![
            SkillFile::new("SKILL.md", body.as_bytes().to_vec()),
            SkillFile::new("scripts/run.py", b"print(1)".to_vec()),
        ],
    }
}

// FR-skill-4
#[tokio::test]
async fn a_new_version_keeps_the_switch_and_the_ticks() {
    let db = Db::open(&temp_dir("skills-versions")).unwrap();
    let (id, v) = db.skill_save(skill("xlsx", "one")).await.unwrap();
    assert_eq!(v, 1);
    db.skill_set_enabled(id, false).await.unwrap();
    db.skill_set_ticks(7, vec![id]).await.unwrap();
    let (same, v2) = db.skill_save(skill("XLSX", "two")).await.unwrap();
    assert_eq!((same, v2), (id, 2));
    let row = db.skill_get(id).await.unwrap().unwrap();
    assert!(!row.enabled);
    assert_eq!(row.scripts, 1);
    assert_eq!(db.skill_ticks_of_bot(7).await.unwrap(), [id]);
    let old = db.skill_files(id, Some(1)).await.unwrap();
    assert_eq!(old[0].content, b"one");
    assert_eq!(db.skill_files(id, None).await.unwrap()[0].content, b"two");
    assert_eq!(db.skill_versions(id).await.unwrap().len(), 2);
}

#[tokio::test]
async fn names_are_unique_until_deleted_and_deleted_ones_expire() {
    let db = Db::open(&temp_dir("skills-delete")).unwrap();
    let (a, _) = db.skill_save(skill("pdf", "x")).await.unwrap();
    assert!(db.skill_by_name("PDF").await.unwrap().is_some());
    assert!(db.skill_delete(a).await.unwrap());
    assert!(db.skill_by_name("pdf").await.unwrap().is_none());
    let (b, _) = db.skill_save(skill("pdf", "y")).await.unwrap();
    assert_ne!(a, b);
    assert!(db.skill_undelete(a).await.is_err());
    assert_eq!(db.skills_list(true).await.unwrap().len(), 1);
    assert!(db.skills_purge(now_ms()).await.unwrap().is_empty());
    let later = now_ms() + KEEP_DELETED_MS + 1000;
    assert_eq!(db.skills_purge(later).await.unwrap(), [a]);
    assert!(db.skill_get(a).await.unwrap().is_none());
}
