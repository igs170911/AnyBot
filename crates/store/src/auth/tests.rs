//! Tests of the password hash and devices.

use crate::Db;
use crate::test_support::temp_dir;

#[tokio::test]
async fn password_is_set_once_and_devices_can_be_revoked() {
    let db = Db::open(&temp_dir("auth")).unwrap();
    assert_eq!(db.password_hash().await.unwrap(), None);
    assert!(db.set_password_hash_if_unset("h1".into()).await.unwrap());
    assert!(!db.set_password_hash_if_unset("h2".into()).await.unwrap());
    assert_eq!(db.password_hash().await.unwrap().as_deref(), Some("h1"));

    db.create_device("d1".into(), "phone".into(), "ua".into(), "t1".into())
        .await
        .unwrap();
    let d = db.device_by_token("t1").await.unwrap().unwrap();
    assert_eq!((d.id.as_str(), d.name.as_str()), ("d1", "phone"));
    assert_eq!(db.list_devices().await.unwrap().len(), 1);
    assert!(db.revoke_device("d1").await.unwrap());
    assert!(!db.revoke_device("d1").await.unwrap());
    assert!(db.device_by_token("t1").await.unwrap().is_none());
    assert!(db.list_devices().await.unwrap().is_empty());
}
