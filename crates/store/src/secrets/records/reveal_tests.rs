//! Tests of opening secrets: the audited use by a Bot and the list for the output filter.

use serde_json::{Value, json};

use crate::error::Error;
use crate::secrets::{FileSource, Kind, NewSecret, Use, Vault};
use crate::test_support::temp_dir;
use crate::{Db, NewBot};

fn vault(db: &Db) -> Vault {
    Vault::new(std::sync::Arc::new(FileSource::new(
        db.path().parent().unwrap(),
    )))
}

fn new(kind: Kind, name: &str, bots: Vec<i64>, value: &str) -> NewSecret {
    NewSecret {
        kind,
        name: name.into(),
        env_name: (kind == Kind::CommandKey).then(|| "TOKEN".to_owned()),
        hint: String::new(),
        bots,
        value: value.into(),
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

fn using(bot_id: i64) -> Use<'static> {
    Use {
        bot_id,
        purpose: "curl {{secret:t}}",
        approved_by: "規則",
    }
}

fn refused_code(e: &Error) -> String {
    let Error::BadSecret(coded) = e else {
        panic!("not a refusal: {e:?}");
    };
    anybot_core::decode(coded).unwrap().0
}

#[tokio::test]
async fn an_allowed_bot_gets_the_value_and_the_use_is_logged() {
    let db = Db::open(&temp_dir("reveal-ok")).unwrap();
    let v = vault(&db);
    let b = bot(&db, "甲").await;
    let id = v
        .add_secret(&db, new(Kind::CommandKey, "t", vec![b], "tok-123"))
        .await
        .unwrap();
    let before = db.tail_seq().await.unwrap();
    assert_eq!(
        v.reveal_for_bot(&db, id, using(b)).await.unwrap(),
        "tok-123"
    );
    let events = db.read_since(before, 10).await.unwrap();
    assert_eq!(events.len(), 1);
    let e = &events[0].data;
    assert_eq!(
        (e.kind.as_str(), e.actor.as_str(), e.bot_id),
        ("secret", "bot", Some(b))
    );
    let body: Value = serde_json::from_str(&e.body).unwrap();
    assert_eq!(body["action"], "use");
    assert_eq!(body["approved_by"], "規則");
    assert_eq!(body["purpose"], "curl {{secret:t}}");
    assert!(!e.body.contains("tok-123"), "the log never holds the value");
}

#[tokio::test]
async fn a_bot_that_is_not_listed_is_refused_and_nothing_is_recorded() {
    let db = Db::open(&temp_dir("reveal-denied")).unwrap();
    let v = vault(&db);
    let (a, other) = (bot(&db, "甲").await, bot(&db, "乙").await);
    let id = v
        .add_secret(&db, new(Kind::CommandKey, "t", vec![a], "tok"))
        .await
        .unwrap();
    let before = db.tail_seq().await.unwrap();
    let err = v.reveal_for_bot(&db, id, using(other)).await.unwrap_err();
    assert_eq!(refused_code(&err), "secret_not_allowed");
    assert_eq!(db.tail_seq().await.unwrap(), before);
    assert!(
        v.secret_info(&db, id)
            .await
            .unwrap()
            .unwrap()
            .last_used
            .is_none()
    );
}

// FR-sec-4
#[tokio::test]
async fn only_command_keys_may_be_opened_for_a_bot() {
    let db = Db::open(&temp_dir("reveal-kind")).unwrap();
    let v = vault(&db);
    let b = bot(&db, "甲").await;
    let service = v
        .add_secret(&db, new(Kind::ServiceKey, "s", vec![b], "svc"))
        .await
        .unwrap();
    let err = v.reveal_for_bot(&db, service, using(b)).await.unwrap_err();
    assert_eq!(refused_code(&err), "secret_not_allowed");
}

#[tokio::test]
async fn an_unknown_secret_is_not_found() {
    let db = Db::open(&temp_dir("reveal-missing")).unwrap();
    let v = vault(&db);
    let err = v.reveal_for_bot(&db, 404, using(1)).await.unwrap_err();
    assert!(matches!(err, Error::NoSuchSecret(404)));
}

#[tokio::test]
async fn the_last_use_falls_back_to_a_generic_name_for_a_deleted_bot_row() {
    let db = Db::open(&temp_dir("reveal-ghost")).unwrap();
    let v = vault(&db);
    // Bot 77 does not exist in the table, but is on the list of allowed ids.
    let id = v
        .add_secret(&db, new(Kind::CommandKey, "t", vec![77], "tok"))
        .await
        .unwrap();
    v.reveal_for_bot(&db, id, using(77)).await.unwrap();
    let last = v
        .secret_info(&db, id)
        .await
        .unwrap()
        .unwrap()
        .last_used
        .unwrap();
    assert_eq!(last.by, "Bot 77");
}

#[tokio::test]
async fn the_filter_list_is_empty_without_secrets_and_opens_each_value_otherwise() {
    let db = Db::open(&temp_dir("reveal-all")).unwrap();
    let v = vault(&db);
    assert!(v.all_plain(&db).await.unwrap().is_empty());
    v.add_secret(&db, new(Kind::ServiceKey, "svc", vec![], "plain-key"))
        .await
        .unwrap();
    let login =
        json!({"sites": ["https://a.example"], "username": "me", "password": "Hunter2-pass"});
    v.add_secret(&db, new(Kind::Login, "site", vec![], &login.to_string()))
        .await
        .unwrap();
    let mut pairs = v.all_plain(&db).await.unwrap();
    pairs.sort();
    let shown: Vec<(&str, &str)> = pairs
        .iter()
        .map(|(n, p)| (n.as_str(), p.as_str()))
        .collect();
    assert!(shown.contains(&("svc", "plain-key")));
    assert!(shown.contains(&("site", "Hunter2-pass")));
    assert!(
        !shown.iter().any(|(_, p)| *p == "me"),
        "a user name is not something to hide"
    );
}
