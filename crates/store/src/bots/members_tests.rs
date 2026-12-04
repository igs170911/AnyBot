//! Tests of group chats: who may be a member, default names, order, and the log.

use crate::error::Error;
use crate::test_support::temp_dir;
use crate::{Db, NewBot};

async fn bot(db: &Db, name: &str) -> i64 {
    db.create_bot(NewBot {
        name: name.into(),
        description: String::new(),
        instructions: String::new(),
        face: anybot_core::face_from_name(name),
        pinned: true,
        sort: None,
        group_id: None,
    })
    .await
    .unwrap()
    .id
}

async fn three(db: &Db) -> (i64, i64, i64) {
    (
        bot(db, "甲").await,
        bot(db, "乙").await,
        bot(db, "丙").await,
    )
}

// FR-bot-28
#[tokio::test]
async fn a_group_without_members_starts_with_the_first_three_bots() {
    let db = Db::open(&temp_dir("members-default")).unwrap();
    let (a, b, c) = three(&db).await;
    bot(&db, "丁").await;
    let g = db.create_group_chat(None, None).await.unwrap();
    assert_eq!(g.kind, "group");
    // a new group is not pinned (使用者 12-04)
    assert!(!g.pinned);
    assert_eq!(db.group_members(g.id).await.unwrap(), [a, b, c]);
}

#[tokio::test]
async fn unnamed_groups_are_numbered_when_the_name_is_taken() {
    let db = Db::open(&temp_dir("members-names")).unwrap();
    three(&db).await;
    let first = db.create_group_chat(None, None).await.unwrap();
    let second = db.create_group_chat(None, None).await.unwrap();
    let third = db.create_group_chat(None, None).await.unwrap();
    assert_eq!(first.name, "群組聊天");
    assert_eq!(second.name, "群組聊天（2）");
    assert_eq!(third.name, "群組聊天（3）");
}

#[tokio::test]
async fn a_chosen_name_that_is_taken_is_refused() {
    let db = Db::open(&temp_dir("members-taken")).unwrap();
    let (a, b, _) = three(&db).await;
    let err = db
        .create_group_chat(Some("甲".into()), Some(vec![a, b]))
        .await
        .unwrap_err();
    assert!(matches!(err, Error::BotNameTaken(n) if n == "甲"));
    let ok = db
        .create_group_chat(Some("讀書會".into()), Some(vec![b, a]))
        .await
        .unwrap();
    assert_eq!(ok.name, "讀書會");
    assert_eq!(
        db.group_members(ok.id).await.unwrap(),
        [b, a],
        "order is kept"
    );
}

#[tokio::test]
async fn a_group_needs_two_bots() {
    let db = Db::open(&temp_dir("members-small")).unwrap();
    let a = bot(&db, "甲").await;
    let none = db.create_group_chat(None, None).await;
    assert!(
        matches!(none, Err(Error::GroupTooSmall)),
        "only one Bot exists"
    );
    let one = db.create_group_chat(None, Some(vec![a])).await;
    assert!(matches!(one, Err(Error::GroupTooSmall)));
    assert_eq!(
        db.list_bots(false).await.unwrap().len(),
        1,
        "nothing was made"
    );
}

#[tokio::test]
async fn members_must_be_live_distinct_bots() {
    let db = Db::open(&temp_dir("members-bad")).unwrap();
    let (a, b, c) = three(&db).await;
    db.delete_bot(c).await.unwrap();
    let group = db.create_group_chat(None, Some(vec![a, b])).await.unwrap();
    for bad in [vec![a, a], vec![a, c], vec![a, 999], vec![a, group.id]] {
        let out = db.create_group_chat(None, Some(bad.clone())).await;
        assert!(matches!(out, Err(Error::BadMembers)), "{bad:?}");
    }
    assert_eq!(
        db.list_bots(false).await.unwrap().len(),
        3,
        "no half-made group"
    );
}

#[tokio::test]
async fn a_plain_bot_has_no_members() {
    let db = Db::open(&temp_dir("members-plain")).unwrap();
    let a = bot(&db, "甲").await;
    assert!(db.group_members(a).await.unwrap().is_empty());
    assert!(db.all_group_members().await.unwrap().is_empty());
}

#[tokio::test]
async fn all_members_come_grouped_by_chat_in_speaking_order() {
    let db = Db::open(&temp_dir("members-all")).unwrap();
    let (a, b, c) = three(&db).await;
    let g1 = db.create_group_chat(None, Some(vec![c, a])).await.unwrap();
    let g2 = db
        .create_group_chat(None, Some(vec![a, b, c]))
        .await
        .unwrap();
    assert_eq!(
        db.all_group_members().await.unwrap(),
        [(g1.id, vec![c, a]), (g2.id, vec![a, b, c])]
    );
}

#[tokio::test]
async fn replacing_members_changes_order_and_is_logged() {
    let db = Db::open(&temp_dir("members-set")).unwrap();
    let (a, b, c) = three(&db).await;
    let g = db.create_group_chat(None, Some(vec![a, b])).await.unwrap();
    let before = db.tail_seq().await.unwrap();
    assert!(db.set_group_members(g.id, vec![c, b, a]).await.unwrap());
    assert_eq!(db.group_members(g.id).await.unwrap(), [c, b, a]);
    let events = db.read_since(before, 10).await.unwrap();
    let e = events
        .iter()
        .find(|e| e.data.kind == "group.members_changed")
        .expect("a change is logged");
    assert_eq!(e.data.bot_id, Some(g.id));
    let body: serde_json::Value = serde_json::from_str(&e.data.body).unwrap();
    assert_eq!(body["members"], serde_json::json!([c, b, a]));
}

#[tokio::test]
async fn only_a_live_group_can_have_its_members_replaced() {
    let db = Db::open(&temp_dir("members-set-no")).unwrap();
    let (a, b, c) = three(&db).await;
    let g = db.create_group_chat(None, Some(vec![a, b])).await.unwrap();
    assert!(
        !db.set_group_members(a, vec![b, c]).await.unwrap(),
        "a Bot is no group"
    );
    assert!(!db.set_group_members(999, vec![a, b]).await.unwrap());
    let bad = db.set_group_members(g.id, vec![a, a]).await;
    assert!(matches!(bad, Err(Error::BadMembers)));
    assert_eq!(
        db.group_members(g.id).await.unwrap(),
        [a, b],
        "a refusal changes nothing"
    );
    db.delete_bot(g.id).await.unwrap();
    assert!(
        !db.set_group_members(g.id, vec![a, b]).await.unwrap(),
        "deleted group"
    );
}
