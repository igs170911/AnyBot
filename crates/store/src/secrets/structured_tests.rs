//! Logins, cards and contacts through the vault: add, list, change, reveal, mask.

use std::sync::Arc;

use serde_json::json;

use super::tests::Memory;
use super::{Kind, NewSecret, SecretPatch, Vault};
use crate::Db;
use crate::test_support::temp_dir;

fn new(kind: Kind, name: &str, fields: &serde_json::Value) -> NewSecret {
    NewSecret {
        kind,
        name: name.to_owned(),
        env_name: None,
        hint: "for Threads".to_owned(),
        bots: Vec::new(),
        value: fields.to_string(),
    }
}

#[tokio::test]
async fn login_card_contact_roundtrip_and_safe_listing() {
    let db = Db::open(&temp_dir("secret-kinds")).unwrap();
    let vault = Vault::new(Arc::new(Memory::default()));
    let login = json!({"sites": ["https://threads.net"], "username": "me", "password": "Hunter2-pass", "totp": "GEZDGNBVGY3TQOJQ"});
    vault
        .add_secret(&db, new(Kind::Login, "threads", &login))
        .await
        .unwrap();
    let card =
        json!({"number": "4242 4242 4242 4242", "expiry": "12/29", "cvv": "987", "holder": "A B"});
    vault
        .add_secret(&db, new(Kind::Card, "visa", &card))
        .await
        .unwrap();
    let who = json!({"name": "Dan", "phone": "0912-345-678", "email": "d@x.io"});
    vault
        .add_secret(&db, new(Kind::Contact, "me", &who))
        .await
        .unwrap();

    let listed = format!("{:?}", vault.list_secrets(&db).await.unwrap());
    // digits-only values are checked quoted: a millisecond time in the listing can contain them (#437)
    for secret in [
        "Hunter2-pass",
        "GEZDGNBV",
        "4242424242424242",
        "\"987\"",
        "0912-345-678",
    ] {
        assert!(!listed.contains(secret), "{secret} leaked: {listed}");
    }
    assert!(listed.contains("threads.net") && listed.contains("visa") && listed.contains("4242"));

    // The filter hides what a Bot must never print, field by field.
    let r = vault.redactor(&db).await.unwrap();
    let said = r.redact("pw Hunter2-pass card 4242424242424242 cvv 987 totp GEZDGNBVGY3TQOJQ");
    for secret in ["Hunter2-pass", "4242424242424242", "GEZDGNBV"] {
        assert!(!said.contains(secret), "{said}");
    }
}

// FR-sec-6
#[tokio::test]
async fn editing_keeps_other_fields_and_locks_the_card_number() {
    let db = Db::open(&temp_dir("secret-kinds-edit")).unwrap();
    let vault = Vault::new(Arc::new(Memory::default()));
    let login = json!({"sites": ["https://a.com"], "username": "me", "password": "old-pass-1", "totp": "GEZDGNBVGY3TQOJQ"});
    let l = vault
        .add_secret(&db, new(Kind::Login, "a", &login))
        .await
        .unwrap();
    let card =
        json!({"number": "4242 4242 4242 4242", "expiry": "12/29", "cvv": "987", "holder": "A B"});
    let c = vault
        .add_secret(&db, new(Kind::Card, "visa", &card))
        .await
        .unwrap();
    let who = json!({"name": "Dan", "phone": "0912-345-678", "email": "d@x.io"});
    let p = vault
        .add_secret(&db, new(Kind::Contact, "me", &who))
        .await
        .unwrap();
    let patch = SecretPatch {
        value: Some(json!({"password": "New-pass-99"}).to_string()),
        ..Default::default()
    };
    assert!(vault.update_secret(&db, l, patch).await.unwrap());
    let shown = vault.reveal_for_user(&db, l).await.unwrap().unwrap();
    assert_eq!(shown.value["password"], "New-pass-99");
    assert_eq!(shown.value["username"], "me");
    assert_eq!(shown.totp_code.as_deref().map(str::len), Some(6));
    let renumber = SecretPatch {
        value: Some(json!({"number": "5555555555554444"}).to_string()),
        ..Default::default()
    };
    assert!(vault.update_secret(&db, c, renumber).await.is_err());
    let holder = SecretPatch {
        value: Some(json!({"holder": "C D"}).to_string()),
        ..Default::default()
    };
    assert!(vault.update_secret(&db, c, holder).await.unwrap());
    let info = vault.secret_info(&db, c).await.unwrap().unwrap();
    assert_eq!(info.meta["last4"], "4242");
    assert_eq!(
        vault.reveal_for_user(&db, c).await.unwrap().unwrap().value["holder"],
        "C D"
    );
    assert_eq!(
        vault.reveal_for_user(&db, p).await.unwrap().unwrap().value["email"],
        "d@x.io"
    );
    assert!(vault.reveal_for_user(&db, 999).await.unwrap().is_none());
    // A bad value is refused as a whole.
    assert!(
        vault
            .add_secret(
                &db,
                new(
                    Kind::Card,
                    "bad",
                    &json!({"number": "4242424242424241", "expiry": "12/29"})
                )
            )
            .await
            .is_err()
    );
    // A string-valued kind still reveals a plain string.
    let k = vault
        .add_secret(
            &db,
            NewSecret {
                kind: Kind::ServiceKey,
                value: "sk-123456".into(),
                ..new(Kind::ServiceKey, "k", &json!({}))
            },
        )
        .await
        .unwrap();
    assert_eq!(
        vault.reveal_for_user(&db, k).await.unwrap().unwrap().value,
        "sk-123456"
    );
}
