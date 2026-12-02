//! Tests of Bot storage.

use anybot_core::face_from_name;

use crate::test_support::temp_dir;
use crate::{Db, Error, NewBot, NewProvider};

fn new_bot(name: &str) -> NewBot {
    NewBot {
        name: name.into(),
        description: String::new(),
        instructions: String::new(),
        face: face_from_name(name),
        pinned: true,
        sort: None,
        group_id: None,
    }
}

#[tokio::test]
async fn bot_name_is_unique_ignoring_case() {
    let db = Db::open(&temp_dir("bot-unique")).unwrap();
    let a = db.create_bot(new_bot("Ann")).await.unwrap();
    let err = db.create_bot(new_bot("ANN")).await.unwrap_err();
    assert_eq!(err.to_string(), "已經有叫 ANN 的 Bot");
    // a deleted Bot frees its name; restoring then clashes
    assert!(db.delete_bot(a.id).await.unwrap());
    let b = db.create_bot(new_bot("ann")).await.unwrap();
    assert!(matches!(
        db.restore_bot(a.id).await,
        Err(Error::BotNameTaken(_))
    ));
    assert!(db.delete_bot(b.id).await.unwrap());
    assert!(db.restore_bot(a.id).await.unwrap().is_some());
    // renaming onto another live name is refused
    db.create_bot(new_bot("Bob")).await.unwrap();
    let mut rename = new_bot("bob");
    rename.sort = Some(3);
    assert!(db.update_bot(a.id, rename).await.is_err());
}

#[tokio::test]
async fn models_and_events() {
    let db = Db::open(&temp_dir("bot-models")).unwrap();
    let bot = db.create_bot(new_bot("Cy")).await.unwrap();
    let p = db
        .add_provider(NewProvider::api("p", "openai", "http://x/v1"))
        .await
        .unwrap();
    let m = |rank, provider_id| crate::BotModel {
        rank,
        provider_id,
        model: "m".into(),
        thinking: "auto".into(),
    };
    assert!(matches!(
        db.set_bot_models(bot.id, vec![m(0, 999)]).await,
        Err(Error::NoSuchProvider(999))
    ));
    assert!(
        db.set_bot_models(bot.id, vec![m(0, p.id), m(1, p.id)])
            .await
            .unwrap()
    );
    assert_eq!(db.get_bot_models(bot.id).await.unwrap().len(), 2);
    assert!(db.set_bot_models(bot.id, vec![]).await.unwrap());
    assert!(db.get_bot_models(bot.id).await.unwrap().is_empty());
    let kinds: Vec<String> = db
        .read_since(0, 100)
        .await
        .unwrap()
        .into_iter()
        .map(|e| e.data.kind)
        .filter(|k| k.starts_with("bot."))
        .collect();
    assert_eq!(
        kinds,
        ["bot.created", "bot.models_changed", "bot.models_changed"]
    );
}

#[tokio::test]
async fn provider_in_use_cannot_be_deleted() {
    let db = Db::open(&temp_dir("provider-in-use")).unwrap();
    let p = db
        .add_provider(NewProvider::api("p", "openai", "http://x/v1"))
        .await
        .unwrap();
    let a = db.create_bot(new_bot("小研")).await.unwrap();
    let b = db.create_bot(new_bot("小寫")).await.unwrap();
    let m = |rank| crate::BotModel {
        rank,
        provider_id: p.id,
        model: "m".into(),
        thinking: "auto".into(),
    };
    for bot in [&a, &b] {
        db.set_bot_models(bot.id, vec![m(0)]).await.unwrap();
    }
    let err = db.delete_provider(p.id).await.unwrap_err();
    assert_eq!(
        err.to_string(),
        "這些 Bot 還在用這個服務：小寫、小研。先幫它們換模型"
    );
    assert!(db.get_provider(p.id).await.unwrap().is_some());
    assert_eq!(db.get_bot_models(a.id).await.unwrap().len(), 1);
    for bot in [&a, &b] {
        db.set_bot_models(bot.id, vec![]).await.unwrap();
    }
    assert!(db.delete_provider(p.id).await.unwrap());
}

#[tokio::test]
async fn group_chat_takes_first_three_bots_and_numbers_its_name() {
    let db = Db::open(&temp_dir("group-chat")).unwrap();
    assert!(matches!(
        db.create_group_chat(None, None).await,
        Err(Error::GroupTooSmall)
    ));
    let mut ids = Vec::new();
    for n in ["A", "B", "C", "D"] {
        ids.push(db.create_bot(new_bot(n)).await.unwrap().id);
    }
    let g = db.create_group_chat(None, None).await.unwrap();
    assert_eq!((g.kind.as_str(), g.name.as_str()), ("group", "群組聊天"));
    assert_eq!(db.group_members(g.id).await.unwrap(), ids[..3]);
    let g2 = db.create_group_chat(None, None).await.unwrap();
    assert_eq!(g2.name, "群組聊天（2）");
    assert!(db.get_bot_models(g.id).await.unwrap().is_empty());
}

#[tokio::test]
async fn group_members_must_be_live_bots_and_follow_the_given_order() {
    let db = Db::open(&temp_dir("group-members")).unwrap();
    let a = db.create_bot(new_bot("A")).await.unwrap();
    let b = db.create_bot(new_bot("B")).await.unwrap();
    let c = db.create_bot(new_bot("C")).await.unwrap();
    let g = db.create_group_chat(None, None).await.unwrap();
    assert!(db.set_group_members(g.id, vec![c.id, a.id]).await.unwrap());
    assert_eq!(db.group_members(g.id).await.unwrap(), vec![c.id, a.id]);
    // a group, an unknown id, or a repeat is refused
    for bad in [vec![a.id, g.id], vec![a.id, 999], vec![a.id, a.id]] {
        assert!(matches!(
            db.set_group_members(g.id, bad).await,
            Err(Error::BadMembers)
        ));
    }
    // a plain Bot is not a group
    assert!(!db.set_group_members(a.id, vec![b.id]).await.unwrap());
}

#[tokio::test]
async fn deleting_a_bot_removes_it_from_every_group() {
    let db = Db::open(&temp_dir("group-delete")).unwrap();
    let a = db.create_bot(new_bot("A")).await.unwrap();
    let b = db.create_bot(new_bot("B")).await.unwrap();
    let c = db.create_bot(new_bot("C")).await.unwrap();
    let g = db.create_group_chat(None, None).await.unwrap();
    assert!(db.delete_bot(b.id).await.unwrap());
    assert_eq!(db.group_members(g.id).await.unwrap(), vec![a.id, c.id]);
}

// FR-bot-14
#[tokio::test]
async fn text_and_model_limits_hold_at_the_store() {
    let db = Db::open(&temp_dir("bot-limits")).unwrap();
    let max = anybot_core::NAME_MAX;
    assert!(db.create_bot(new_bot(&"n".repeat(max))).await.is_ok());
    for bad in [String::new(), "  ".into(), "n".repeat(max + 1)] {
        assert!(matches!(
            db.create_bot(new_bot(&bad)).await,
            Err(Error::BadBotText("bot_name_length"))
        ));
    }
    let bot = db.create_bot(new_bot("ok")).await.unwrap();
    let mut long = new_bot("ok");
    long.description = "d".repeat(anybot_core::DESCRIPTION_MAX + 1);
    assert!(matches!(
        db.update_bot(bot.id, long).await,
        Err(Error::BadBotText("desc_long"))
    ));
    let mut long = new_bot("ok");
    long.instructions = "i".repeat(anybot_core::INSTRUCTIONS_MAX + 1);
    assert!(matches!(
        db.update_bot(bot.id, long).await,
        Err(Error::BadBotText("instructions_long"))
    ));
    let p = db
        .add_provider(NewProvider::api("p", "openai", "http://x/v1"))
        .await
        .unwrap();
    for (model, thinking) in [("", "auto"), ("m", "galaxy")] {
        let m = crate::BotModel {
            rank: 0,
            provider_id: p.id,
            model: model.into(),
            thinking: thinking.into(),
        };
        assert!(matches!(
            db.set_bot_models(bot.id, vec![m]).await,
            Err(Error::BadBotText(_))
        ));
    }
}
