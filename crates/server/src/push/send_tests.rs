//! Tests of posting one encrypted message: what the push service is sent and how its answer is read.

use std::sync::atomic::Ordering;

use super::*;
use crate::push::vapid;
use crate::test_push::{FakePush, sub_for};
use crate::test_support::{temp_db, vault_of};

async fn keys(name: &str) -> Vapid {
    let db = temp_db(name);
    vapid(&db, &vault_of(&db)).await.unwrap()
}

#[test]
fn only_https_hosts_and_this_machine_over_http_are_endpoints() {
    assert!(valid_endpoint("https://push.example/abc?x=1"));
    assert!(valid_endpoint("http://localhost:8080/x"));
    assert!(!valid_endpoint("https:///no-host"));
    assert!(!valid_endpoint("http://127.0.0.1.evil.example/x"));
    assert!(!valid_endpoint("http://192.168.1.5/x"));
    assert!(!valid_endpoint("javascript://127.0.0.1/"));
}

#[test]
fn the_vapid_audience_is_scheme_host_and_port_only() {
    assert_eq!(
        origin_of("https://fcm.example/fcm/send/abc"),
        "https://fcm.example"
    );
    assert_eq!(
        origin_of("http://127.0.0.1:9000/a/b?c"),
        "http://127.0.0.1:9000"
    );
    assert_eq!(origin_of("https://bare.example"), "https://bare.example");
    assert_eq!(origin_of("no-scheme"), "no-scheme");
}

#[tokio::test]
async fn a_message_is_posted_encrypted_with_ttl_topic_and_vapid_authorisation() {
    let fake = FakePush::start().await;
    let v = keys("send-ok").await;
    let sub = sub_for("d", &format!("{}/send/1", fake.base));
    let out = Pusher::default()
        .send(&v, &sub, b"hello", Some("bot-3"))
        .await;
    assert_eq!(out, Outcome::Sent);
    let hit = fake.last();
    assert_eq!(hit.path, "/send/1");
    assert_eq!(hit.headers["content-encoding"], "aes128gcm");
    assert_eq!(hit.headers["content-type"], "application/octet-stream");
    assert_eq!(hit.headers["ttl"], "86400");
    assert_eq!(hit.headers["urgency"], "normal");
    assert_eq!(hit.headers["topic"], "bot-3");
    let auth = hit.headers["authorization"].to_str().unwrap();
    assert!(auth.starts_with("vapid t="), "{auth}");
    assert!(auth.ends_with(&format!(",k={}", v.public)), "{auth}");
    assert!(hit.body_len > 5 + 16, "the body is the encrypted record");
}

#[tokio::test]
async fn without_a_topic_the_header_is_left_out() {
    let fake = FakePush::start().await;
    let v = keys("send-no-topic").await;
    let sub = sub_for("d", &format!("{}/x", fake.base));
    assert_eq!(
        Pusher::default().send(&v, &sub, b"m", None).await,
        Outcome::Sent
    );
    assert!(fake.last().headers.get("topic").is_none());
}

#[tokio::test]
async fn the_services_answer_decides_sent_gone_or_failed() {
    let fake = FakePush::start().await;
    let v = keys("send-status").await;
    let sub = sub_for("d", &format!("{}/x", fake.base));
    let pusher = Pusher::default();
    for (status, want) in [
        (201, Outcome::Sent),
        (200, Outcome::Sent),
        (404, Outcome::Gone),
        (410, Outcome::Gone),
        (400, Outcome::Failed),
        (429, Outcome::Failed),
        (500, Outcome::Failed),
    ] {
        fake.status.store(status, Ordering::Relaxed);
        assert_eq!(
            pusher.send(&v, &sub, b"m", None).await,
            want,
            "status {status}"
        );
    }
}

#[tokio::test]
async fn keys_that_cannot_be_decoded_mean_the_subscription_is_gone_and_nothing_is_sent() {
    let fake = FakePush::start().await;
    let v = keys("send-badkeys").await;
    let mut sub = sub_for("d", &format!("{}/x", fake.base));
    sub.auth = "!!not base64!!".to_owned();
    assert_eq!(
        Pusher::default().send(&v, &sub, b"m", None).await,
        Outcome::Gone
    );
    assert_eq!(fake.count(), 0);
}

#[tokio::test]
async fn a_browser_key_that_is_not_a_point_fails_without_a_request() {
    let fake = FakePush::start().await;
    let v = keys("send-badpoint").await;
    let mut sub = sub_for("d", &format!("{}/x", fake.base));
    sub.p256dh = crate::push::b64(&[1, 2, 3]);
    assert_eq!(
        Pusher::default().send(&v, &sub, b"m", None).await,
        Outcome::Failed
    );
    assert_eq!(fake.count(), 0);
}

#[tokio::test]
async fn an_unreachable_service_is_a_failure() {
    let v = keys("send-down").await;
    let sub = sub_for("d", "http://127.0.0.1:1/x");
    assert_eq!(
        Pusher::default().send(&v, &sub, b"m", None).await,
        Outcome::Failed
    );
}

#[tokio::test]
async fn a_server_key_that_is_not_a_key_fails_without_a_request() {
    let fake = FakePush::start().await;
    let sub = sub_for("d", &format!("{}/x", fake.base));
    let broken = Vapid {
        secret: "nope".to_owned(),
        public: String::new(),
    };
    assert_eq!(
        Pusher::default().send(&broken, &sub, b"m", None).await,
        Outcome::Failed
    );
    assert_eq!(fake.count(), 0);
}
