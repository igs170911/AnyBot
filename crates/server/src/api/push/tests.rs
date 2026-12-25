//! The push API against a fake push service on a local port.

use anybot_store::{NewEvent, PushKind};
use axum::http::{Method, StatusCode};
use serde_json::json;

use crate::AppState;
use crate::push::{Notice, notify};
use crate::test_push::{FakePush, subscribe_json};
use crate::test_support::{Client, temp_db, vault_of};

async fn login(name: &str) -> (Client, AppState, String) {
    let db = temp_db(name);
    let state = AppState::new(db.clone(), vault_of(&db));
    let mut c = Client::with_state(db.clone(), state.clone());
    let r = c
        .post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    let id = db.list_devices().await.unwrap()[0].id.clone();
    (c, state, id)
}

async fn put(c: &mut Client, path: &str, body: serde_json::Value) -> crate::test_support::Reply {
    c.send(Method::PUT, path, Some(body), &[]).await
}

fn notice(kind: PushKind, thread_id: i64) -> Notice {
    Notice::chat(kind, 3, thread_id, "小研".into(), "做好了".into())
}

#[tokio::test]
async fn key_is_made_once_and_is_a_p256_point() {
    let (mut c, _s, _) = login("push-key").await;
    let a = c.get("/api/push/key").await;
    let b = c.get("/api/push/key").await;
    assert_eq!(a.json, b.json);
    let key = crate::push::unb64(a.json["key"].as_str().unwrap()).unwrap();
    assert_eq!((key.len(), key[0]), (65, 4));
}

#[tokio::test]
async fn subscription_roundtrip_and_validation() {
    let (mut c, _s, _) = login("push-sub").await;
    assert_eq!(
        c.get("/api/push/subscription").await.json["subscribed"],
        false
    );
    let bad = put(
        &mut c,
        "/api/push/subscription",
        json!({"endpoint": "http://evil.example/x", "keys": {"p256dh": "AA", "auth": "AA"}}),
    )
    .await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST);
    let ok = put(
        &mut c,
        "/api/push/subscription",
        subscribe_json("https://push.example/abc"),
    )
    .await;
    assert_eq!(ok.status, StatusCode::OK);
    let st = c.get("/api/push/subscription").await;
    assert_eq!(st.json["subscribed"], true);
    assert_eq!(st.json["kinds"]["approve"], true);
    let k = put(
        &mut c,
        "/api/push/kinds",
        json!({"done": false, "ask": true, "approve": true}),
    )
    .await;
    assert_eq!(k.json["kinds"]["done"], false);
    // Subscribing again keeps the chosen kinds.
    put(
        &mut c,
        "/api/push/subscription",
        subscribe_json("https://push.example/def"),
    )
    .await;
    assert_eq!(
        c.get("/api/push/subscription").await.json["kinds"]["done"],
        false
    );
    let gone = c
        .send(Method::DELETE, "/api/push/subscription", None, &[])
        .await;
    assert_eq!(gone.json["was"], true);
    assert_eq!(
        c.get("/api/push/subscription").await.json["subscribed"],
        false
    );
}

#[tokio::test]
async fn test_message_reaches_the_service_with_the_right_headers() {
    let (mut c, _s, _) = login("push-test").await;
    let fake = FakePush::start().await;
    let none = c.post("/api/push/test", json!({})).await;
    assert_eq!(none.status, StatusCode::CONFLICT);
    let endpoint = format!("{}/send/1", fake.base);
    put(&mut c, "/api/push/subscription", subscribe_json(&endpoint)).await;
    let key = c.get("/api/push/key").await.json["key"]
        .as_str()
        .unwrap()
        .to_owned();
    let r = c.post("/api/push/test", json!({})).await;
    assert_eq!(r.status, StatusCode::OK);
    let hit = fake.last();
    assert_eq!(hit.path, "/send/1");
    let h = &hit.headers;
    assert_eq!(h["content-encoding"], "aes128gcm");
    assert_eq!(h["ttl"], "86400");
    assert_eq!(h["topic"], "anybot-test");
    let auth = h["authorization"].to_str().unwrap();
    assert!(auth.starts_with("vapid t="));
    assert!(auth.ends_with(&format!(",k={key}")));
    assert!(hit.body_len > 86 + 16);
}

#[tokio::test]
async fn gone_subscription_is_dropped() {
    let (mut c, state, _) = login("push-gone").await;
    let fake = FakePush::start().await;
    put(
        &mut c,
        "/api/push/subscription",
        subscribe_json(&format!("{}/x", fake.base)),
    )
    .await;
    fake.status.store(410, std::sync::atomic::Ordering::Relaxed);
    let r = c.post("/api/push/test", json!({})).await;
    assert_eq!(r.status, StatusCode::GONE);
    assert_eq!(
        c.get("/api/push/subscription").await.json["subscribed"],
        false
    );
    // A second device's notify also drops on 404.
    put(
        &mut c,
        "/api/push/subscription",
        subscribe_json(&format!("{}/y", fake.base)),
    )
    .await;
    fake.status.store(404, std::sync::atomic::Ordering::Relaxed);
    assert_eq!(notify(&state, &notice(PushKind::Done, 1)).await, 0);
    assert_eq!(
        c.get("/api/push/subscription").await.json["subscribed"],
        false
    );
}

#[tokio::test]
async fn watching_the_thread_skips_and_kinds_are_respected() {
    let (mut c, state, _) = login("push-skip").await;
    let fake = FakePush::start().await;
    put(
        &mut c,
        "/api/push/subscription",
        subscribe_json(&format!("{}/z", fake.base)),
    )
    .await;
    // Viewing thread 5: a notice for 5 is skipped, one for 6 is sent.
    put(&mut c, "/api/push/presence", json!({"thread_id": 5})).await;
    assert_eq!(notify(&state, &notice(PushKind::Done, 5)).await, 0);
    assert_eq!(fake.count(), 0);
    assert_eq!(notify(&state, &notice(PushKind::Done, 6)).await, 1);
    assert_eq!(fake.last().headers["topic"], "bot-3");
    // Hidden again: thread 5 is sent too.
    put(&mut c, "/api/push/presence", json!({"thread_id": null})).await;
    assert_eq!(notify(&state, &notice(PushKind::Done, 5)).await, 1);
    // Turn "done" off: nothing, but "ask" still arrives.
    put(
        &mut c,
        "/api/push/kinds",
        json!({"done": false, "ask": true, "approve": false}),
    )
    .await;
    let before = fake.count();
    assert_eq!(notify(&state, &notice(PushKind::Done, 5)).await, 0);
    assert_eq!(notify(&state, &notice(PushKind::Approve, 5)).await, 0);
    assert_eq!(notify(&state, &notice(PushKind::Ask, 5)).await, 1);
    assert_eq!(fake.count(), before + 1);
}

/// One event of `bot`'s conversation, as the loop writes it.
async fn happens(state: &AppState, bot: i64, kind: &str, body: serde_json::Value) {
    let mut e = NewEvent::new(kind, "bot", body.to_string());
    (e.bot_id, e.thread_id, e.turn_id) = (Some(bot), Some(2), Some(1));
    state.db().append(e).await.unwrap();
}

#[tokio::test]
async fn a_finished_turn_notifies_and_a_stopped_one_does_not() {
    let (mut c, state, _) = login("push-turn").await;
    let fake = FakePush::start().await;
    put(
        &mut c,
        "/api/push/subscription",
        subscribe_json(&format!("{}/t", fake.base)),
    )
    .await;
    fake.watch(&state).await;
    let said = json!({"text": "## 三家方案\n細節", "interrupted": false});
    happens(&state, 1, "text.done", said.clone()).await;
    happens(&state, 1, "turn.ended", json!({"reason": "done"})).await;
    happens(&state, 2, "text.done", said).await;
    happens(&state, 2, "turn.ended", json!({"reason": "stopped"})).await;
    happens(&state, 3, "turn.ended", json!({"reason": "done"})).await;
    // events are taken in order: once the third is out, the second said nothing
    assert_eq!(fake.topics(2).await, ["bot-1", "bot-3"]);
}

#[tokio::test]
async fn an_approval_card_notifies_the_devices_that_want_it() {
    let (mut c, state, _) = login("push-approve").await;
    let fake = FakePush::start().await;
    put(
        &mut c,
        "/api/push/subscription",
        subscribe_json(&format!("{}/a", fake.base)),
    )
    .await;
    fake.watch(&state).await;
    happens(&state, 1, "gate.asked", json!({"shown": "make test"})).await;
    assert_eq!(fake.topics(1).await, ["bot-1"]);
    // a device that turned 「等你核准」 off hears nothing
    put(
        &mut c,
        "/api/push/kinds",
        json!({"done": true, "ask": true, "approve": false}),
    )
    .await;
    happens(&state, 2, "gate.asked", json!({"shown": "make"})).await;
    happens(&state, 3, "turn.ended", json!({"reason": "done"})).await;
    assert_eq!(fake.topics(2).await, ["bot-1", "bot-3"]);
}

#[tokio::test]
async fn every_card_that_waits_for_the_person_notifies_as_a_question() {
    let (mut c, state, _) = login("push-ask").await;
    let fake = FakePush::start().await;
    put(
        &mut c,
        "/api/push/subscription",
        subscribe_json(&format!("{}/a", fake.base)),
    )
    .await;
    fake.watch(&state).await;
    // the step limit's card waits for an answer as well, or the work stops there and nobody knows
    let kinds = json!({"done": false, "ask": true, "approve": false});
    put(&mut c, "/api/push/kinds", kinds).await;
    happens(
        &state,
        1,
        "loop.paused",
        json!({"kind": "limit", "steps": 8}),
    )
    .await;
    let ask = json!({"kind": "ask", "question": "部署到哪裡？"});
    happens(&state, 2, "loop.paused", ask).await;
    assert_eq!(fake.topics(2).await, ["bot-1", "bot-2"]);
}

#[test]
fn first_line_drops_markdown_marks() {
    use crate::push::first_line_for_tests as f;
    assert_eq!(f("\n## 標題\nbody"), "標題");
    assert_eq!(f("- **粗體**"), "粗體");
    assert_eq!(f(""), "");
}

#[tokio::test]
async fn a_new_choice_of_what_to_be_told_is_kept_for_this_device() {
    let (mut c, s, id) = login("push-kinds").await;
    let sub = subscribe_json("https://push.example/kinds");
    let r = put(&mut c, "/api/push/subscription", sub).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    let kinds = json!({"done": false, "ask": true, "approve": false});
    let r = put(&mut c, "/api/push/kinds", kinds).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    let kept = s.db().get_push_sub(&id).await.unwrap().unwrap();
    assert_eq!((kept.done, kept.ask, kept.approve), (false, true, false));
}
