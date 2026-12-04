//! Round trip and refusals of Bot packs (NFR-bot-4, FR-bot-7 to 9).

use anybot_core::face_from_name;
use serde_json::{Value, json};

use super::PackUse;
use crate::test_support::temp_dir;
use crate::{BotModel, Db, Error, NewBot, NewGateRule, NewProvider, Target};

async fn sample(db: &Db) -> i64 {
    let bot = db
        .create_bot(NewBot {
            name: "Ann".into(),
            description: "desc".into(),
            instructions: "be kind".into(),
            face: face_from_name("Ann"),
            pinned: true,
            sort: None,
            group_id: None,
        })
        .await
        .unwrap();
    let p = db
        .add_provider(NewProvider::api("svc", "openai", "http://x/v1"))
        .await
        .unwrap();
    let m = |rank| BotModel {
        rank,
        provider_id: p.id,
        model: "m".into(),
        thinking: "deep".into(),
    };
    db.set_bot_models(bot.id, vec![m(0), m(1)]).await.unwrap();
    for (k, v) in [
        ("bot.max_steps", json!(50)),
        ("bot.permission_mode", json!("allow_all")),
        ("bot.work_dir", json!("~/x")),
    ] {
        db.set_setting(k, Target::Bot(bot.id), v, "t")
            .await
            .unwrap();
    }
    db.gate_add_rule(
        bot.id,
        NewGateRule {
            category: "command".into(),
            action: "run".into(),
            target: "rm".into(),
            machine: "*".into(),
            result: "block".into(),
            note: "mine".into(),
            enabled: false,
            hook: Default::default(),
        },
    )
    .await
    .unwrap();
    bot.id
}

/// What must survive a trip: everything but the name and the permission mode.
fn same_but_name_and_mode(a: &Value, b: &Value) -> bool {
    let strip = |v: &Value| {
        let mut v = v.clone();
        v["bot"]["name"] = Value::Null;
        v["settings"]["bot.permission_mode"] = Value::Null;
        // the data folder is a place on this computer
        for r in v["rules"].as_array_mut().unwrap() {
            if r["note"] == "@datadir" {
                r["target"] = Value::Null;
            }
        }
        v
    };
    strip(a) == strip(b)
}

// FR-bot-8, NFR-bot-4
#[tokio::test]
async fn export_then_import_gives_identical_settings() {
    let db = Db::open(&temp_dir("pack-round")).unwrap();
    let id = sample(&db).await;
    let out = db.export_bot(id, true).await.unwrap();
    let file = out.to_string();
    let how = PackUse {
        foreign: true,
        ..PackUse::default()
    };
    let made = db
        .import_bot(&serde_json::from_str(&file).unwrap(), how)
        .await
        .unwrap();
    assert_ne!(made.id, id);
    assert_eq!(made.name, "Ann 2");
    let again = db.export_bot(made.id, true).await.unwrap();
    assert!(same_but_name_and_mode(&out, &again), "{out}\n{again}");
    assert_eq!(again["settings"]["bot.permission_mode"], "rules");
    assert_eq!(out["settings"]["bot.permission_mode"], "allow_all");
    // the file holds no ids of this computer
    assert!(!file.contains("provider_id"));
}

// FR-bot-7
#[tokio::test]
async fn copy_keeps_everything_but_has_no_conversation() {
    let db = Db::open(&temp_dir("pack-copy")).unwrap();
    let id = sample(&db).await;
    let copy = db.copy_bot(id, " (copy)", "").await.unwrap();
    assert_eq!(copy.name, "Ann (copy)");
    let (a, b) = (
        db.export_bot(id, false).await.unwrap(),
        db.export_bot(copy.id, false).await.unwrap(),
    );
    let mut b2 = b.clone();
    b2["bot"]["name"] = a["bot"]["name"].clone();
    assert_eq!(a, b2);
    assert_eq!(b["settings"]["bot.permission_mode"], "allow_all");
    assert!(
        db.list_threads(copy.id, false, None, 10, "d")
            .await
            .unwrap()
            .is_empty()
    );
}

// FR-bot-9
#[tokio::test]
async fn import_refuses_bad_files_and_unknown_machines_become_local() {
    let db = Db::open(&temp_dir("pack-bad")).unwrap();
    let id = sample(&db).await;
    let ok = db.export_bot(id, true).await.unwrap();
    let mut wrong = ok.clone();
    wrong["anybot"] = json!(9);
    assert!(matches!(
        db.import_bot(&wrong, PackUse::default()).await,
        Err(Error::BadPack(_))
    ));
    let mut range = ok.clone();
    range["settings"]["bot.max_steps"] = json!(0);
    assert!(db.import_bot(&range, PackUse::default()).await.is_err());
    // a setting cut from the list (wiki 103) in an older file is left out
    let mut old = ok.clone();
    old["settings"]["bot.stuck_action"] = json!("stop");
    db.import_bot(&old, PackUse::default()).await.unwrap();
    assert_eq!(stored(&db, "bot.stuck_action").await, 0);
    let mut long = ok.clone();
    long["bot"]["name"] = json!("x".repeat(anybot_core::NAME_MAX + 1));
    assert!(matches!(
        db.import_bot(&long, PackUse::default()).await,
        Err(Error::BadBotText(_))
    ));
    let mut far = ok.clone();
    far["rules"][0]["machine"] = json!("m-from-elsewhere");
    let made = db.import_bot(&far, PackUse::default()).await.unwrap();
    let rules = db.gate_rules(made.id).await.unwrap();
    assert_eq!(rules[0].machine, "host");
    // nothing half-made was left by the refused files (the sample, the
    // older file and the far one)
    assert_eq!(db.list_bots(false).await.unwrap().len(), 3);
}

// FR-bot-21, NFR-bot-2
/// NFR-bot-2, import side: a file with any setting out of range is refused whole.
#[tokio::test]
async fn import_refuses_every_out_of_range_setting() {
    use anybot_core::{SETTINGS, Scope};
    let db = Db::open(&temp_dir("pack-refuse-all")).unwrap();
    let id = sample(&db).await;
    let ok = db.export_bot(id, true).await.unwrap();
    for d in SETTINGS.iter().filter(|d| d.scope == Scope::Bot) {
        for bad in d.refused_values() {
            let mut pack = ok.clone();
            pack["settings"][d.key] = bad.clone();
            let r = db.import_bot(&pack, PackUse::default()).await;
            assert!(r.is_err(), "{} took {bad}", d.key);
        }
    }
    let mut pack = ok.clone();
    pack["models"][0]["thinking"] = json!("galaxy-brain");
    assert!(db.import_bot(&pack, PackUse::default()).await.is_err());
    assert_eq!(db.list_bots(false).await.unwrap().len(), 1);
}

/// How many stored values the setting `key` has.
async fn stored(db: &Db, key: &'static str) -> i64 {
    db.read(move |c| {
        Ok(
            c.query_row("SELECT COUNT(*) FROM settings WHERE key = ?1", [key], |r| {
                r.get(0)
            })?,
        )
    })
    .await
    .unwrap()
}

// FR-bot-9, FR-mach-11
#[tokio::test]
async fn a_file_leaves_out_the_machines_of_this_host_and_a_copy_keeps_them() {
    let db = Db::open(&temp_dir("pack-machines")).unwrap();
    let id = sample(&db).await;
    let nas = db
        .add_machine(
            "nas".into(),
            "h".into(),
            String::new(),
            "{}".into(),
            "1".into(),
        )
        .await
        .unwrap();
    db.allow_machine(id, nas).await.unwrap();
    db.set_setting(
        "bot.machine_default",
        Target::Bot(id),
        json!(nas.to_string()),
        "t",
    )
    .await
    .unwrap();
    let file = db.export_bot(id, true).await.unwrap();
    assert!(file["settings"].get("bot.machines").is_none());
    assert!(file["settings"].get("bot.machine_default").is_none());
    let copy = db.export_bot(id, false).await.unwrap();
    assert!(copy["settings"].get("bot.machines").is_some());
}
