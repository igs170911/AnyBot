//! Tests of rail sections.

use anybot_core::face_from_name;

use crate::test_support::temp_dir;
use crate::{Db, Error, NewBot};

fn bot_in(name: &str, group_id: Option<i64>) -> NewBot {
    NewBot {
        name: name.into(),
        description: String::new(),
        instructions: String::new(),
        face: face_from_name(name),
        pinned: false,
        sort: None,
        group_id,
    }
}

#[tokio::test]
async fn names_are_checked_and_unique() {
    let db = Db::open(&temp_dir("group-names")).unwrap();
    let g = db.create_group("  工作 ").await.unwrap();
    assert_eq!(g.name, "工作");
    assert!(matches!(
        db.create_group("工作").await,
        Err(Error::GroupNameTaken)
    ));
    db.create_group("Work").await.unwrap();
    assert!(matches!(
        db.create_group("WORK").await,
        Err(Error::GroupNameTaken)
    ));
    assert!(matches!(
        db.create_group("   ").await,
        Err(Error::BadGroupName)
    ));
    let long = "字".repeat(21);
    assert!(matches!(
        db.create_group(&long).await,
        Err(Error::BadGroupName)
    ));
    // renaming onto another name is refused, renaming to itself is fine
    assert!(db.rename_group(g.id, "work").await.is_err());
    let r = db.rename_group(g.id, "工作").await.unwrap().unwrap();
    assert_eq!(r.name, "工作");
    assert!(db.rename_group(999, "x").await.unwrap().is_none());
}

#[tokio::test]
async fn delete_keeps_bots_without_a_group() {
    let db = Db::open(&temp_dir("group-delete")).unwrap();
    let g = db.create_group("工作").await.unwrap();
    let bot = db.create_bot(bot_in("Ann", Some(g.id))).await.unwrap();
    assert_eq!(bot.group_id, Some(g.id));
    assert!(db.delete_group(g.id).await.unwrap());
    let after = db.get_bot(bot.id).await.unwrap().unwrap();
    assert_eq!(after.group_id, None);
    assert!(!db.delete_group(g.id).await.unwrap());
    assert!(db.list_groups().await.unwrap().is_empty());
}

#[tokio::test]
async fn move_changes_the_order() {
    let db = Db::open(&temp_dir("group-move")).unwrap();
    let a = db.create_group("A").await.unwrap();
    let b = db.create_group("B").await.unwrap();
    let c = db.create_group("C").await.unwrap();
    let names = |v: Vec<crate::Group>| v.into_iter().map(|g| g.name).collect::<Vec<_>>();
    assert!(db.move_group(c.id, true).await.unwrap());
    assert_eq!(names(db.list_groups().await.unwrap()), ["A", "C", "B"]);
    assert!(db.move_group(a.id, true).await.unwrap()); // already first
    assert!(db.move_group(a.id, false).await.unwrap());
    assert_eq!(names(db.list_groups().await.unwrap()), ["C", "A", "B"]);
    assert!(!db.move_group(999, true).await.unwrap());
    assert!(db.move_group(b.id, false).await.unwrap()); // already last
    assert_eq!(names(db.list_groups().await.unwrap()), ["C", "A", "B"]);
}

#[tokio::test]
async fn bot_group_must_exist_and_changes_are_logged() {
    let db = Db::open(&temp_dir("group-bot")).unwrap();
    assert!(matches!(
        db.create_bot(bot_in("Ann", Some(7))).await,
        Err(Error::NoSuchGroup(7))
    ));
    let g = db.create_group("工作").await.unwrap();
    let bot = db.create_bot(bot_in("Ann", None)).await.unwrap();
    db.update_bot(bot.id, bot_in("Ann", Some(g.id)))
        .await
        .unwrap();
    assert!(matches!(
        db.update_bot(bot.id, bot_in("Ann", Some(7))).await,
        Err(Error::NoSuchGroup(7))
    ));
    let events = db.read_since(0, 100).await.unwrap();
    let kinds: Vec<&str> = events.iter().map(|e| e.data.kind.as_str()).collect();
    assert!(kinds.contains(&"group.created"));
    let changed = events
        .iter()
        .find(|e| e.data.kind == "bot.changed")
        .unwrap();
    assert!(changed.data.body.contains("\"group\""));
}
