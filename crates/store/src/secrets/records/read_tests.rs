//! Tests of reading secrets without values: the list, one by id, what uses a secret and last use.

use serde_json::json;

use crate::secrets::{FileSource, Kind, NewSecret, Use, Vault};
use crate::test_support::temp_dir;
use crate::{Db, NewBot, NewProvider};

fn vault(db: &Db) -> Vault {
    Vault::new(std::sync::Arc::new(FileSource::new(
        db.path().parent().unwrap(),
    )))
}

fn command_key(name: &str, env: &str, bots: Vec<i64>) -> NewSecret {
    NewSecret {
        kind: Kind::CommandKey,
        name: name.into(),
        env_name: Some(env.into()),
        hint: "for git".into(),
        bots,
        value: "ghp_value".into(),
    }
}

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

#[tokio::test]
async fn nothing_is_listed_before_any_secret_exists() {
    let db = Db::open(&temp_dir("sread-empty")).unwrap();
    let v = vault(&db);
    assert!(v.list_secrets(&db).await.unwrap().is_empty());
    assert!(v.secret_info(&db, 1).await.unwrap().is_none());
}

#[tokio::test]
async fn the_list_is_newest_first_and_never_holds_the_value() {
    let db = Db::open(&temp_dir("sread-list")).unwrap();
    let v = vault(&db);
    let first = v
        .add_secret(&db, command_key("one", "ONE", vec![]))
        .await
        .unwrap();
    let second = v
        .add_secret(&db, command_key("two", "TWO", vec![]))
        .await
        .unwrap();
    let list = v.list_secrets(&db).await.unwrap();
    assert_eq!(
        list.iter().map(|s| s.id).collect::<Vec<_>>(),
        [second, first]
    );
    assert!(!format!("{list:?}").contains("ghp_value"));
    let one = v.secret_info(&db, first).await.unwrap().unwrap();
    assert_eq!(
        (
            one.kind.as_str(),
            one.name.as_str(),
            one.env_name.as_deref(),
            one.hint.as_str()
        ),
        ("command_key", "one", Some("ONE"), "for git")
    );
    assert!(one.last_used.is_none() && one.used_by.is_empty());
    assert!(one.created_ms > 0 && one.updated_ms >= one.created_ms);
}

#[tokio::test]
async fn allowed_bots_and_login_meta_are_read_back() {
    let db = Db::open(&temp_dir("sread-meta")).unwrap();
    let v = vault(&db);
    let b = bot(&db, "甲").await;
    let key = v
        .add_secret(&db, command_key("k", "K", vec![b]))
        .await
        .unwrap();
    let login =
        json!({"sites": ["https://threads.net"], "username": "me", "password": "Hunter2-pass"});
    let new = NewSecret {
        kind: Kind::Login,
        name: "threads".into(),
        env_name: None,
        hint: String::new(),
        bots: vec![],
        value: login.to_string(),
    };
    let id = v.add_secret(&db, new).await.unwrap();
    assert_eq!(v.secret_info(&db, key).await.unwrap().unwrap().bots, [b]);
    let meta = v.secret_info(&db, id).await.unwrap().unwrap().meta;
    assert_eq!(meta["username"], "me");
    assert_eq!(meta["sites"], json!(["https://threads.net"]));
    assert!(meta.to_string().find("Hunter2").is_none());
}

#[tokio::test]
async fn unreadable_bots_and_meta_columns_read_as_empty() {
    let db = Db::open(&temp_dir("sread-broken")).unwrap();
    let v = vault(&db);
    let id = v
        .add_secret(&db, command_key("k", "K", vec![1]))
        .await
        .unwrap();
    rusqlite::Connection::open(db.path())
        .unwrap()
        .execute(
            "UPDATE secrets SET bots_json = 'oops', meta_json = 'oops' WHERE id = ?1",
            [id],
        )
        .unwrap();
    let info = v.secret_info(&db, id).await.unwrap().unwrap();
    assert!(info.bots.is_empty());
    assert!(info.meta.is_null());
}

#[tokio::test]
async fn a_secret_says_which_service_https_and_push_hold_it() {
    let db = Db::open(&temp_dir("sread-usedby")).unwrap();
    let v = vault(&db);
    let p = db
        .add_provider(NewProvider::api("Claude 主力", "anthropic", "http://h"))
        .await
        .unwrap();
    v.set_provider_key(&db, p.id, "k", "key-1").await.unwrap();
    let provider_secret = db
        .get_provider(p.id)
        .await
        .unwrap()
        .unwrap()
        .key_secret_id
        .unwrap();
    let svc = v.secret_info(&db, provider_secret).await.unwrap().unwrap();
    let (code, params) = anybot_core::decode(&svc.used_by[0]).unwrap();
    assert_eq!(code, "used_by_service");
    assert_eq!(params, vec![("name".to_owned(), "Claude 主力".to_owned())]);

    let https = v.put(&db, "https-key", "pem").await.unwrap();
    let push = v.put(&db, "vapid-key", "priv").await.unwrap();
    rusqlite::Connection::open(db.path())
        .unwrap()
        .execute(
            "INSERT INTO https_certs (role, cert_pem, key_secret_id, expires_ms, updated_ms)
             VALUES ('site', 'pem', ?1, 1, 1)",
            [https],
        )
        .unwrap();
    db.put_vapid("pub", push).await.unwrap();
    let h = v.secret_info(&db, https).await.unwrap().unwrap();
    let w = v.secret_info(&db, push).await.unwrap().unwrap();
    assert_eq!(
        anybot_core::decode(&h.used_by[0]).unwrap().0,
        "used_by_https"
    );
    assert_eq!(
        anybot_core::decode(&w.used_by[0]).unwrap().0,
        "used_by_push"
    );
}

// FR-sec-22
#[tokio::test]
async fn last_use_names_the_bot_and_purpose() {
    let db = Db::open(&temp_dir("sread-lastuse")).unwrap();
    let v = vault(&db);
    let b = bot(&db, "小幫手").await;
    let id = v
        .add_secret(&db, command_key("k", "K", vec![b]))
        .await
        .unwrap();
    let using = Use {
        bot_id: b,
        purpose: "git push",
        approved_by: "user",
    };
    v.reveal_for_bot(&db, id, using).await.unwrap();
    let last = v
        .secret_info(&db, id)
        .await
        .unwrap()
        .unwrap()
        .last_used
        .unwrap();
    assert_eq!(
        (last.by.as_str(), last.purpose.as_str()),
        ("小幫手", "git push")
    );
    assert!(last.at_ms > 0);
}
