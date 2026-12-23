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
    let d = db.device_by_token("t1", None).await.unwrap().unwrap();
    assert_eq!((d.id.as_str(), d.name.as_str()), ("d1", "phone"));
    assert_eq!(db.list_devices().await.unwrap().len(), 1);
    assert!(db.revoke_device("d1").await.unwrap());
    assert!(!db.revoke_device("d1").await.unwrap());
    assert!(db.device_by_token("t1", None).await.unwrap().is_none());
    assert!(db.list_devices().await.unwrap().is_empty());
}

#[tokio::test]
async fn a_device_shows_where_it_is_used_from_now_not_where_it_signed_in() {
    let db = Db::open(&temp_dir("auth-ip")).unwrap();
    let ip = |s: &str| Some(s.parse().unwrap());
    db.create_device("d1".into(), "phone".into(), "ua".into(), "t1".into())
        .await
        .unwrap();
    let home = db
        .device_by_token("t1", ip("::ffff:10.0.0.7"))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(home.last_ip, "10.0.0.7");
    // half a minute later, from somewhere else
    db.write(|c| {
        c.execute("UPDATE devices SET last_seen_ms = last_seen_ms - 40000", [])?;
        Ok(())
    })
    .await
    .unwrap();
    db.device_by_token("t1", ip("192.168.1.5")).await.unwrap();
    assert_eq!(db.list_devices().await.unwrap()[0].last_ip, "192.168.1.5");
    // asked for without an address: the known one stays
    db.device_by_token("t1", None).await.unwrap();
    assert_eq!(db.list_devices().await.unwrap()[0].last_ip, "192.168.1.5");
}

#[tokio::test]
async fn devices_from_before_get_the_address_of_their_last_sign_in() {
    let dir = temp_dir("auth-ip-mig");
    let at = crate::MIGRATIONS
        .iter()
        .position(|m| m.name == "0086_device_ip");
    let old = Db::open_with(&dir, &crate::MIGRATIONS[..at.unwrap()]).unwrap();
    old.write(|c| {
        c.execute_batch(
            r#"INSERT INTO devices (id, name, user_agent, token_hash, created_ms, last_seen_ms)
               VALUES ('d1', 'a', 'ua', 't1', 2, 2), ('d2', 'b', 'ua', 't2', 1, 1);
               INSERT INTO events (at_ms, kind, actor, body, v)
               VALUES (1, 'auth.login', 'you', '{"device_id":"d1","ip":"10.0.0.7"}', 1),
                      (2, 'auth.logout', 'you', '{"device_id":"d2"}', 1);"#,
        )?;
        Ok(())
    })
    .await
    .unwrap();
    drop(old);
    let list = Db::open(&dir).unwrap().list_devices().await.unwrap();
    let ips: Vec<&str> = list.iter().map(|d| d.last_ip.as_str()).collect();
    assert_eq!(ips, ["10.0.0.7", ""]);
}
