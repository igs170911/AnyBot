//! Tests of the VAPID key and push subscriptions: storing, replacing and who gets a notification.

use super::{PushKind, PushSub};
use crate::Db;
use crate::test_support::temp_dir;

fn sub(device: &str, endpoint: &str, kinds: (bool, bool, bool)) -> PushSub {
    PushSub {
        device_id: device.into(),
        endpoint: endpoint.into(),
        p256dh: "key".into(),
        auth: "auth".into(),
        done: kinds.0,
        ask: kinds.1,
        approve: kinds.2,
    }
}

async fn device(db: &Db, id: &str) {
    db.create_device(id.into(), id.into(), "ua".into(), format!("hash-{id}"))
        .await
        .unwrap();
}

async fn secret(db: &Db) -> i64 {
    let vault = crate::Vault::new(std::sync::Arc::new(crate::FileSource::new(
        db.path().parent().unwrap(),
    )));
    vault.put(db, "vapid", "private").await.unwrap()
}

#[tokio::test]
async fn the_first_vapid_key_wins() {
    let db = Db::open(&temp_dir("push-vapid")).unwrap();
    assert!(db.get_vapid().await.unwrap().is_none());
    let (s1, s2) = (secret(&db).await, secret(&db).await);
    assert!(db.put_vapid("pub-1", s1).await.unwrap());
    assert!(
        !db.put_vapid("pub-2", s2).await.unwrap(),
        "a late second key loses"
    );
    assert_eq!(
        db.get_vapid().await.unwrap(),
        Some(("pub-1".to_owned(), s1))
    );
}

#[tokio::test]
async fn a_subscription_is_stored_replaced_and_deleted() {
    let db = Db::open(&temp_dir("push-sub")).unwrap();
    assert!(db.get_push_sub("d1").await.unwrap().is_none());
    device(&db, "d1").await;
    db.put_push_sub(sub("d1", "https://push/a", (true, false, false)))
        .await
        .unwrap();
    assert_eq!(
        db.get_push_sub("d1").await.unwrap(),
        Some(sub("d1", "https://push/a", (true, false, false)))
    );
    db.put_push_sub(sub("d1", "https://push/b", (false, true, true)))
        .await
        .unwrap();
    let now = db.get_push_sub("d1").await.unwrap().unwrap();
    assert_eq!(now.endpoint, "https://push/b");
    assert_eq!((now.done, now.ask, now.approve), (false, true, true));
    assert!(db.delete_push_sub("d1").await.unwrap());
    assert!(
        !db.delete_push_sub("d1").await.unwrap(),
        "nothing left to delete"
    );
    assert!(db.get_push_sub("d1").await.unwrap().is_none());
}

#[tokio::test]
async fn a_dead_endpoint_removes_every_subscription_that_uses_it() {
    let db = Db::open(&temp_dir("push-endpoint")).unwrap();
    for d in ["d1", "d2", "d3"] {
        device(&db, d).await;
    }
    db.put_push_sub(sub("d1", "https://push/dead", (true, true, true)))
        .await
        .unwrap();
    db.put_push_sub(sub("d2", "https://push/dead", (true, true, true)))
        .await
        .unwrap();
    db.put_push_sub(sub("d3", "https://push/live", (true, true, true)))
        .await
        .unwrap();
    db.delete_push_endpoint("https://push/dead").await.unwrap();
    assert!(db.get_push_sub("d1").await.unwrap().is_none());
    assert!(db.get_push_sub("d2").await.unwrap().is_none());
    assert!(db.get_push_sub("d3").await.unwrap().is_some());
    db.delete_push_endpoint("https://push/never-seen")
        .await
        .unwrap();
}

#[tokio::test]
async fn a_subscription_needs_a_known_device() {
    let db = Db::open(&temp_dir("push-orphan")).unwrap();
    let out = db.put_push_sub(sub("ghost", "e", (true, true, true))).await;
    assert!(out.is_err());
    assert!(db.get_push_sub("ghost").await.unwrap().is_none());
}

#[tokio::test]
async fn targets_want_the_kind_and_belong_to_a_device_that_is_not_revoked() {
    let db = Db::open(&temp_dir("push-targets")).unwrap();
    for d in ["done-only", "ask-only", "all", "revoked"] {
        device(&db, d).await;
    }
    db.put_push_sub(sub("done-only", "e1", (true, false, false)))
        .await
        .unwrap();
    db.put_push_sub(sub("ask-only", "e2", (false, true, false)))
        .await
        .unwrap();
    db.put_push_sub(sub("all", "e3", (true, true, true)))
        .await
        .unwrap();
    db.put_push_sub(sub("revoked", "e4", (true, true, true)))
        .await
        .unwrap();
    db.revoke_device("revoked").await.unwrap();
    let ids = |mut v: Vec<PushSub>| {
        v.sort_by(|a, b| a.device_id.cmp(&b.device_id));
        v.into_iter().map(|s| s.device_id).collect::<Vec<_>>()
    };
    assert_eq!(
        ids(db.push_targets(PushKind::Done).await.unwrap()),
        ["all", "done-only"]
    );
    assert_eq!(
        ids(db.push_targets(PushKind::Ask).await.unwrap()),
        ["all", "ask-only"]
    );
    assert_eq!(
        ids(db.push_targets(PushKind::Approve).await.unwrap()),
        ["all"]
    );
}
