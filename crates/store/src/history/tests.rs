//! Tests of the change history and putting changes back (FR-bot-23, FR-set-5).

use anybot_core::face_from_name;
use serde_json::json;

use crate::test_support::temp_dir;
use crate::{BotModel, Db, NewBot, NewProvider, Target};

fn new_bot(name: &str) -> NewBot {
    NewBot {
        name: name.into(),
        description: String::new(),
        instructions: "old text".into(),
        face: face_from_name(name),
        pinned: false,
        sort: None,
        group_id: None,
    }
}

// FR-bot-23
#[tokio::test]
async fn every_bot_change_is_listed_with_before_and_after_and_can_be_put_back() {
    let db = Db::open(&temp_dir("hist-bot")).unwrap();
    let bot = db.create_bot(new_bot("Ann")).await.unwrap();
    let mut b = new_bot("Ann");
    b.name = "Anna".into();
    b.instructions = "new text".into();
    db.update_bot(bot.id, b).await.unwrap();
    db.set_setting("bot.max_steps", Target::Bot(bot.id), json!(50), "device:d1")
        .await
        .unwrap();
    let p = db
        .add_provider(NewProvider::api("svc", "openai", "http://x/v1"))
        .await
        .unwrap();
    let m = |model: &str| BotModel {
        rank: 0,
        provider_id: p.id,
        model: model.into(),
        thinking: "auto".into(),
    };
    db.set_bot_models(bot.id, vec![m("a")]).await.unwrap();
    db.set_bot_models(bot.id, vec![m("b")]).await.unwrap();

    let h = db.bot_history(bot.id, 50).await.unwrap();
    let keys: Vec<(&str, &str)> = h.iter().map(|c| (c.kind, c.key.as_str())).collect();
    assert_eq!(
        keys,
        [
            ("models", "models"),
            ("models", "models"),
            ("setting", "bot.max_steps"),
            ("field", "name"),
            ("field", "instructions")
        ]
    );
    let name = h.iter().find(|c| c.key == "name").unwrap();
    assert_eq!(
        (name.before.clone(), name.after.clone()),
        (json!("Ann"), json!("Anna"))
    );
    assert!(h.iter().all(|c| c.restorable));
    assert_eq!(h[2].before, json!(null));
    assert_eq!(h[2].actor, "device:d1");

    db.revert_change(name.seq, Some("name"), "device:d1")
        .await
        .unwrap();
    let now = db.get_bot(bot.id).await.unwrap().unwrap();
    assert_eq!(now.name, "Ann");
    assert_eq!(now.instructions, "new text");
    db.revert_change(h[2].seq, None, "device:d1").await.unwrap();
    let ctx = crate::ViewCtx {
        bot: Some(bot.id),
        device: None,
    };
    let (v, _) = db.get_setting("bot.max_steps", ctx).await.unwrap();
    assert_eq!(v, json!(8000));
    db.revert_change(h[0].seq, None, "device:d1").await.unwrap();
    assert_eq!(db.get_bot_models(bot.id).await.unwrap()[0].model, "a");
    // putting back is itself in the list
    assert!(db.bot_history(bot.id, 50).await.unwrap().len() >= 8);
}

#[tokio::test]
async fn system_history_holds_only_system_settings() {
    let db = Db::open(&temp_dir("hist-sys")).unwrap();
    let key = "provider.idle_timeout_s";
    db.set_setting(key, Target::System, json!(60), "device:d1")
        .await
        .unwrap();
    let theme = Target::Device("d1".into());
    db.set_setting("appearance.theme", theme, json!("dark"), "device:d1")
        .await
        .unwrap();
    let h = db.system_history(50).await.unwrap();
    assert_eq!(h.len(), 1);
    assert_eq!(
        (h[0].before.clone(), h[0].after.clone()),
        (json!(null), json!(60))
    );
    db.revert_change(h[0].seq, None, "device:d1").await.unwrap();
    assert_eq!(db.system_history(50).await.unwrap().len(), 2);
    // a change that is not in the log cannot be put back
    assert!(db.revert_change(9999, None, "x").await.is_err());
}
