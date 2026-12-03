//! Tests of the three setting layers and the change log.

use serde_json::{Value, json};

use crate::test_support::temp_dir;
use crate::{Db, Error, Source, Target, ViewCtx};

fn bot(id: i64) -> ViewCtx {
    ViewCtx {
        bot: Some(id),
        device: None,
    }
}

// FR-bot-20
#[tokio::test]
async fn bot_value_wins_over_default() {
    let db = Db::open(&temp_dir("set-layers")).unwrap();
    let k = "bot.max_steps";
    assert_eq!(
        db.get_setting(k, bot(1)).await.unwrap(),
        (json!(8000), Source::Builtin)
    );
    db.set_setting(k, Target::Default, json!(500), "t")
        .await
        .unwrap();
    assert_eq!(
        db.get_setting(k, bot(1)).await.unwrap(),
        (json!(500), Source::Default)
    );
    db.set_setting(k, Target::Bot(1), json!(20), "t")
        .await
        .unwrap();
    assert_eq!(
        db.get_setting(k, bot(1)).await.unwrap(),
        (json!(20), Source::Bot)
    );
    assert_eq!(
        db.get_setting(k, bot(2)).await.unwrap(),
        (json!(500), Source::Default)
    );
    let dev = ViewCtx {
        bot: None,
        device: Some("d1".into()),
    };
    let t = "appearance.theme";
    db.set_setting(t, Target::System, json!("dark"), "t")
        .await
        .unwrap();
    assert_eq!(
        db.get_setting(t, dev.clone()).await.unwrap(),
        (json!("dark"), Source::System)
    );
    db.set_setting(t, Target::Device("d1".into()), json!("light"), "t")
        .await
        .unwrap();
    assert_eq!(
        db.get_setting(t, dev).await.unwrap(),
        (json!("light"), Source::Device)
    );
}

// FR-set-5
#[tokio::test]
async fn out_of_range_is_refused() {
    let db = Db::open(&temp_dir("set-refuse")).unwrap();
    let err = db
        .set_setting("server.port", Target::System, json!(80), "t")
        .await
        .unwrap_err();
    assert_eq!(err.to_string(), "超出範圍：1024～65535");
    let bad_target = db
        .set_setting("server.port", Target::Bot(1), json!(8080), "t")
        .await;
    assert!(matches!(bad_target, Err(Error::BadTarget(_))));
    let got = db
        .get_setting("server.port", ViewCtx::default())
        .await
        .unwrap();
    assert_eq!(got, (json!(7700), Source::Builtin));
    let conn = rusqlite::Connection::open(db.path()).unwrap();
    let n: i64 = conn
        .query_row("SELECT count(*) FROM settings", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 0);
}

#[tokio::test]
async fn change_is_logged_and_revertible() {
    let db = Db::open(&temp_dir("set-log")).unwrap();
    let k = "bot.max_steps";
    let first = db
        .set_setting(k, Target::Bot(7), json!(30), "alice")
        .await
        .unwrap();
    let second = db
        .set_setting(k, Target::Bot(7), json!(40), "bob")
        .await
        .unwrap();
    let events = db.read_since(0, 10).await.unwrap();
    assert_eq!(events.len(), 2);
    assert_eq!(events[1].data.kind, "setting.changed");
    assert_eq!(events[1].data.actor, "bob");
    let body: Value = serde_json::from_str(&events[1].data.body).unwrap();
    assert_eq!(body["before"], json!(30));
    assert_eq!(body["after"], json!(40));
    assert_eq!(body["scope"], json!("bot"));
    assert_eq!(body["owner"], json!("7"));
    let ctx = ViewCtx {
        bot: Some(7),
        device: None,
    };
    db.revert_setting(second, "carol").await.unwrap();
    assert_eq!(
        db.get_setting(k, ctx.clone()).await.unwrap(),
        (json!(30), Source::Bot)
    );
    // Reverting the first change (before = null) removes the row again.
    db.revert_setting(first, "carol").await.unwrap();
    assert_eq!(
        db.get_setting(k, ctx.clone()).await.unwrap(),
        (json!(8000), Source::Builtin)
    );
    // Reset of a missing row logs nothing; reset of a present row does.
    assert_eq!(
        db.reset_setting(k, Target::Bot(7), "x").await.unwrap(),
        None
    );
    db.set_setting(k, Target::Bot(7), json!(5), "x")
        .await
        .unwrap();
    assert!(
        db.reset_setting(k, Target::Bot(7), "x")
            .await
            .unwrap()
            .is_some()
    );
    let last = db.read_since(0, 100).await.unwrap().pop().unwrap();
    let body: Value = serde_json::from_str(&last.data.body).unwrap();
    assert_eq!(
        (body["before"].clone(), body["after"].clone()),
        (json!(5), Value::Null)
    );
    assert!(db.revert_setting(9999, "x").await.is_err());
}

// FR-bot-20
#[tokio::test]
async fn bot_setting_falls_back_to_default() {
    let db = Db::open(&temp_dir("set-bot-fallback")).unwrap();
    let k = "bot.tools.files";
    let own = |id| ViewCtx {
        bot: Some(id),
        device: None,
    };
    assert_eq!(
        db.get_setting(k, own(1)).await.unwrap(),
        (json!(false), Source::Builtin)
    );
    db.set_setting(k, Target::Default, json!(true), "t")
        .await
        .unwrap();
    assert_eq!(
        db.get_setting(k, own(1)).await.unwrap(),
        (json!(true), Source::Default)
    );
    db.set_setting(k, Target::Bot(1), json!(false), "t")
        .await
        .unwrap();
    assert_eq!(
        db.get_setting(k, own(1)).await.unwrap(),
        (json!(false), Source::Bot)
    );
    db.reset_setting(k, Target::Bot(1), "t").await.unwrap();
    assert_eq!(
        db.get_setting(k, own(1)).await.unwrap(),
        (json!(true), Source::Default)
    );
    assert!(
        db.set_setting(k, Target::System, json!(true), "t")
            .await
            .is_err()
    );
}

// NFR-bot-2
/// NFR-bot-2, store side: every setting, at the layer it belongs to, refuses
/// every value the registry says it must; nothing is written and nothing is logged.
#[tokio::test]
async fn every_setting_refuses_out_of_range_values_without_a_trace() {
    use anybot_core::{SETTINGS, Scope};
    let db = Db::open(&temp_dir("set-refuse-all")).unwrap();
    let bot = db
        .create_bot(crate::NewBot {
            name: "Z".into(),
            description: String::new(),
            instructions: String::new(),
            face: anybot_core::face_from_name("Z"),
            pinned: false,
            sort: None,
            group_id: None,
        })
        .await
        .unwrap();
    let before = db.tail_seq().await.unwrap();
    for d in SETTINGS {
        let target = match d.scope {
            Scope::System => Target::System,
            Scope::Bot => Target::Bot(bot.id),
            Scope::Device => Target::Device("d1".into()),
        };
        for bad in d.refused_values() {
            let r = db
                .set_setting(d.key, target.clone(), bad.clone(), "t")
                .await;
            assert!(r.is_err(), "{} took {bad}", d.key);
        }
        let ctx = ViewCtx {
            bot: Some(bot.id),
            device: Some("d1".into()),
        };
        let (v, source) = db.get_setting(d.key, ctx).await.unwrap();
        assert_eq!(
            (v, source),
            (d.default_value(), Source::Builtin),
            "{}",
            d.key
        );
    }
    assert_eq!(db.tail_seq().await.unwrap(), before);
}

const MIGRATION_0031: &str = include_str!("../../migrations/0031_cut_settings.sql");

/// An older database that holds values of the settings cut on 12-04 (wiki
/// 103) loses them, and keeps every other value.
#[tokio::test]
async fn the_cut_settings_are_dropped_from_an_older_database() {
    let db = Db::open(&temp_dir("settings-0031")).unwrap();
    db.set_setting("bot.max_steps", Target::Bot(3), json!(40), "t")
        .await
        .unwrap();
    db.write(|c| {
        for (scope, owner, key) in [
            ("bot", "3", "bot.stuck_action"),
            ("default", "", "bot.context_tokens"),
            ("system", "", "provider.idle_timeout_s"),
            ("system", "", "system.timezone"),
        ] {
            c.execute(
                "INSERT INTO settings (scope, owner, key, value_json, updated_ms)
                 VALUES (?1, ?2, ?3, '1', 0)",
                [scope, owner, key],
            )?;
        }
        Ok(())
    })
    .await
    .unwrap();
    db.write(|c| Ok(c.execute_batch(MIGRATION_0031)?))
        .await
        .unwrap();
    let left: Vec<String> = db
        .read(|c| {
            let mut q = c.prepare("SELECT key FROM settings ORDER BY key")?;
            let rows = q.query_map([], |r| r.get(0))?;
            Ok(rows.collect::<std::result::Result<_, _>>()?)
        })
        .await
        .unwrap();
    assert_eq!(left, ["bot.max_steps"]);
    for key in anybot_core::CUT_SETTINGS {
        assert!(MIGRATION_0031.contains(&format!("'{key}'")), "{key}");
    }
}
