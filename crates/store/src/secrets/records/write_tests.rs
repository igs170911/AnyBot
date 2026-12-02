//! Tests of adding, changing and deleting secrets: refusals, the activity log and the output filter.

use serde_json::{Value, json};

use super::plain_use;
use crate::error::Error;
use crate::secrets::{FileSource, Kind, NewSecret, SecretPatch, Vault};
use crate::test_support::temp_dir;
use crate::{Db, NewProvider};

fn vault(db: &Db) -> Vault {
    Vault::new(std::sync::Arc::new(FileSource::new(
        db.path().parent().unwrap(),
    )))
}

fn key(name: &str, value: &str) -> NewSecret {
    NewSecret {
        kind: Kind::CommandKey,
        name: name.into(),
        env_name: Some("TOKEN".into()),
        hint: "h".into(),
        bots: vec![],
        value: value.into(),
    }
}

fn code_of(e: &Error) -> String {
    let Error::BadSecret(coded) = e else {
        panic!("not a refusal: {e:?}");
    };
    anybot_core::decode(coded).unwrap().0
}

async fn log_of(db: &Db, after: u64) -> Vec<Value> {
    let events = db.read_since(after, 50).await.unwrap();
    events
        .iter()
        .filter(|e| e.data.kind == "secret")
        .map(|e| serde_json::from_str(&e.data.body).unwrap())
        .collect()
}

#[test]
fn a_use_is_written_as_a_plain_word_for_logs() {
    let svc = anybot_core::coded("used_by_service", &[("name", "Claude")]);
    assert_eq!(plain_use(&svc), "Claude");
    assert_eq!(plain_use(&anybot_core::coded("used_by_service", &[])), "");
    assert_eq!(
        plain_use(&anybot_core::coded("used_by_https", &[])),
        "https"
    );
    assert_eq!(plain_use(&anybot_core::coded("used_by_push", &[])), "push");
    assert_eq!(plain_use("already plain"), "already plain");
}

#[tokio::test]
async fn adding_checks_name_value_and_variable_name() {
    let db = Db::open(&temp_dir("swrite-checks")).unwrap();
    let v = vault(&db);
    let mut bad_env = key("a", "v");
    bad_env.env_name = Some("1BAD".into());
    let mut no_env = key("a", "v");
    no_env.env_name = None;
    let cases = [
        (key("", "v"), "secret_name_empty"),
        (key(" padded ", "v"), "secret_name_empty"),
        (key(&"n".repeat(41), "v"), "secret_name_long"),
        (key("{x}", "v"), "secret_name_braces"),
        (key("ok", ""), "secret_value_empty"),
        (bad_env, "secret_env_bad"),
        (no_env, "secret_env_bad"),
    ];
    for (new, code) in cases {
        let err = v.add_secret(&db, new).await.unwrap_err();
        assert_eq!(code_of(&err), code);
    }
    assert!(v.list_secrets(&db).await.unwrap().is_empty());
}

#[tokio::test]
async fn a_login_must_come_as_json_fields() {
    let db = Db::open(&temp_dir("swrite-json")).unwrap();
    let v = vault(&db);
    let new = NewSecret {
        kind: Kind::Login,
        name: "site".into(),
        env_name: None,
        hint: String::new(),
        bots: vec![],
        value: "just a password".into(),
    };
    let err = v.add_secret(&db, new).await.unwrap_err();
    assert_eq!(code_of(&err), "secret_fields_bad");
}

#[tokio::test]
async fn a_name_can_be_used_once_and_adding_is_logged_without_the_value() {
    let db = Db::open(&temp_dir("swrite-add")).unwrap();
    let v = vault(&db);
    let before = db.tail_seq().await.unwrap();
    let id = v
        .add_secret(&db, key("token", "sup3r-s3cret"))
        .await
        .unwrap();
    let again = v.add_secret(&db, key("token", "other")).await.unwrap_err();
    assert_eq!(code_of(&again), "secret_name_taken");
    assert_eq!(
        v.reveal_for_request(&db, id).await.unwrap().as_deref(),
        Some("sup3r-s3cret")
    );
    let log = log_of(&db, before).await;
    assert_eq!(log.len(), 1, "a refused add leaves no record");
    assert_eq!(
        (log[0]["action"].as_str(), log[0]["name"].as_str()),
        (Some("add"), Some("token"))
    );
    assert_eq!(log[0]["detail"]["kind"], "command_key");
    assert!(!log[0].to_string().contains("sup3r"));
}

#[tokio::test]
async fn changing_a_secret_updates_each_given_field_and_logs_which() {
    let db = Db::open(&temp_dir("swrite-update")).unwrap();
    let v = vault(&db);
    let id = v.add_secret(&db, key("old", "v1")).await.unwrap();
    let before = db.tail_seq().await.unwrap();
    let patch = SecretPatch {
        name: Some("new".into()),
        env_name: Some("GH_TOKEN".into()),
        hint: Some("new hint".into()),
        bots: Some(vec![3, 4]),
        value: Some("v2".into()),
    };
    assert!(v.update_secret(&db, id, patch).await.unwrap());
    let info = v.secret_info(&db, id).await.unwrap().unwrap();
    assert_eq!(
        (
            info.name.as_str(),
            info.env_name.as_deref(),
            info.hint.as_str(),
            info.bots.as_slice()
        ),
        ("new", Some("GH_TOKEN"), "new hint", [3, 4].as_slice())
    );
    assert_eq!(
        v.reveal_for_request(&db, id).await.unwrap().as_deref(),
        Some("v2")
    );
    let log = log_of(&db, before).await;
    assert_eq!(log[0]["action"], "update");
    assert_eq!(log[0]["name"], "new");
    assert_eq!(
        log[0]["detail"]["fields"],
        json!(["name", "env_name", "hint", "bots", "value"])
    );
}

#[tokio::test]
async fn an_empty_patch_only_touches_the_update_time() {
    let db = Db::open(&temp_dir("swrite-empty")).unwrap();
    let v = vault(&db);
    let id = v.add_secret(&db, key("k", "v")).await.unwrap();
    assert!(
        v.update_secret(&db, id, SecretPatch::default())
            .await
            .unwrap()
    );
    let info = v.secret_info(&db, id).await.unwrap().unwrap();
    assert_eq!((info.name.as_str(), info.hint.as_str()), ("k", "h"));
    assert_eq!(
        v.reveal_for_request(&db, id).await.unwrap().as_deref(),
        Some("v")
    );
}

#[tokio::test]
async fn a_bad_patch_is_refused_and_changes_nothing() {
    let db = Db::open(&temp_dir("swrite-badpatch")).unwrap();
    let v = vault(&db);
    let id = v.add_secret(&db, key("a", "v")).await.unwrap();
    v.add_secret(&db, key("b", "v")).await.unwrap();
    let patches = [
        (
            SecretPatch {
                name: Some("{".into()),
                ..Default::default()
            },
            "secret_name_braces",
        ),
        (
            SecretPatch {
                value: Some(String::new()),
                ..Default::default()
            },
            "secret_value_empty",
        ),
        (
            SecretPatch {
                env_name: Some("no-dash".into()),
                ..Default::default()
            },
            "secret_env_bad",
        ),
        (
            SecretPatch {
                name: Some("b".into()),
                ..Default::default()
            },
            "secret_name_taken",
        ),
    ];
    for (patch, code) in patches {
        let err = v.update_secret(&db, id, patch).await.unwrap_err();
        assert_eq!(code_of(&err), code);
    }
    assert_eq!(v.secret_info(&db, id).await.unwrap().unwrap().name, "a");
}

#[tokio::test]
async fn changing_an_unknown_secret_says_so() {
    let db = Db::open(&temp_dir("swrite-unknown")).unwrap();
    let v = vault(&db);
    v.add_secret(&db, key("a", "v")).await.unwrap();
    let before = db.tail_seq().await.unwrap();
    let rename = SecretPatch {
        name: Some("x".into()),
        ..Default::default()
    };
    assert!(!v.update_secret(&db, 99, rename).await.unwrap());
    let revalue = SecretPatch {
        value: Some("x".into()),
        ..Default::default()
    };
    assert!(!v.update_secret(&db, 99, revalue).await.unwrap());
    assert!(log_of(&db, before).await.is_empty());
}

#[tokio::test]
async fn a_login_patch_keeps_the_fields_it_does_not_mention() {
    let db = Db::open(&temp_dir("swrite-merge")).unwrap();
    let v = vault(&db);
    let login =
        json!({"sites": ["https://a.example"], "username": "me", "password": "Hunter2-pass"});
    let new = NewSecret {
        kind: Kind::Login,
        name: "site".into(),
        env_name: None,
        hint: String::new(),
        bots: vec![],
        value: login.to_string(),
    };
    let id = v.add_secret(&db, new).await.unwrap();
    let patch = SecretPatch {
        value: Some(json!({"username": "you"}).to_string()),
        ..Default::default()
    };
    assert!(v.update_secret(&db, id, patch).await.unwrap());
    let stored: Value =
        serde_json::from_str(&v.reveal_for_request(&db, id).await.unwrap().unwrap()).unwrap();
    assert_eq!(
        (stored["username"].as_str(), stored["password"].as_str()),
        (Some("you"), Some("Hunter2-pass"))
    );
    let meta = v.secret_info(&db, id).await.unwrap().unwrap().meta;
    assert_eq!(meta["username"], "you", "the list shows the new user name");
}

#[tokio::test]
async fn the_output_filter_hides_a_new_value_at_once_and_forgets_a_deleted_one() {
    let db = Db::open(&temp_dir("swrite-filter")).unwrap();
    let v = vault(&db);
    let id = v
        .add_secret(&db, key("t", "first-secret-aaaa"))
        .await
        .unwrap();
    assert!(
        !v.redactor(&db)
            .await
            .unwrap()
            .redact("x first-secret-aaaa")
            .contains("aaaa")
    );
    let patch = SecretPatch {
        value: Some("second-secret-bbbb".into()),
        ..Default::default()
    };
    v.update_secret(&db, id, patch).await.unwrap();
    let said = v
        .redactor(&db)
        .await
        .unwrap()
        .redact("x second-secret-bbbb y first-secret-aaaa");
    assert!(!said.contains("bbbb"), "{said}");
    assert!(said.contains("aaaa"), "the old value is no secret any more");
    v.delete_secret(&db, id).await.unwrap();
    let said = v
        .redactor(&db)
        .await
        .unwrap()
        .redact("x second-secret-bbbb");
    assert!(said.contains("bbbb"));
}

#[tokio::test]
async fn deleting_removes_the_secret_and_logs_it() {
    let db = Db::open(&temp_dir("swrite-delete")).unwrap();
    let v = vault(&db);
    let id = v.add_secret(&db, key("gone", "v")).await.unwrap();
    let before = db.tail_seq().await.unwrap();
    assert!(v.delete_secret(&db, id).await.unwrap());
    assert!(v.secret_info(&db, id).await.unwrap().is_none());
    assert!(
        !v.delete_secret(&db, id).await.unwrap(),
        "second time there is nothing to delete"
    );
    let log = log_of(&db, before).await;
    assert_eq!(log.len(), 1);
    assert_eq!(
        (log[0]["action"].as_str(), log[0]["name"].as_str()),
        (Some("delete"), Some("gone"))
    );
}

#[tokio::test]
async fn a_secret_that_a_service_holds_cannot_be_deleted() {
    let db = Db::open(&temp_dir("swrite-inuse")).unwrap();
    let v = vault(&db);
    let p = db
        .add_provider(NewProvider::api("Claude", "anthropic", "http://h"))
        .await
        .unwrap();
    v.set_provider_key(&db, p.id, "k", "key-1").await.unwrap();
    let secret = db
        .get_provider(p.id)
        .await
        .unwrap()
        .unwrap()
        .key_secret_id
        .unwrap();
    let err = v.delete_secret(&db, secret).await.unwrap_err();
    let Error::SecretInUse(coded) = err else {
        panic!("wrong error");
    };
    let (code, params) = anybot_core::decode(&coded).unwrap();
    assert_eq!(code, "secret_in_use");
    assert!(
        params.iter().any(|(k, v)| k == "used" && v == "Claude"),
        "{params:?}"
    );
    assert!(v.secret_info(&db, secret).await.unwrap().is_some());
}
