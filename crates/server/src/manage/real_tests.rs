//! A real model changes AnyBot in a turn (run by `make check-all`, on husky).

use std::time::Duration;

use anybot_provider::husky::Husky;
use axum::http::{Method, StatusCode};
use serde_json::json;

use crate::test_support::{Client, temp_db, vault_of};

async fn login(name: &str) -> (Client, anybot_store::Db) {
    let db = temp_db(name);
    let state = crate::AppState::new(db.clone(), vault_of(&db));
    let mut c = Client::with_state(db.clone(), state);
    let r = c
        .post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    (c, db)
}

async fn thread_of(c: &mut Client, b: i64) -> i64 {
    c.get(&format!("/api/bots/{b}/thread")).await.json["id"]
        .as_i64()
        .unwrap()
}

async fn say(c: &mut Client, thread: i64, text: &str) {
    let r = c
        .post(
            &format!("/api/threads/{thread}/messages"),
            json!({ "client_id": "m1", "text": text }),
        )
        .await;
    assert!(r.status.is_success(), "{}", r.json);
}

async fn mode(c: &mut Client, b: i64) -> String {
    let path = format!("/api/settings/bot.permission_mode?bot={b}");
    c.get(&path).await.json["value"]
        .as_str()
        .unwrap_or("")
        .to_owned()
}

async fn husky_bot(c: &mut Client) -> i64 {
    let h = Husky::load().unwrap_or_else(|e| unreachable!("husky is needed: {e}"));
    let body = json!({ "name": "husky", "protocol": "openai", "base_url": h.url, "key": h.key });
    let provider = c.post("/api/providers", body).await.json["id"]
        .as_i64()
        .unwrap();
    let b = c.post("/api/bots", json!({ "name": "小幫手" })).await.json["id"]
        .as_i64()
        .unwrap();
    let models = json!({ "main": { "provider_id": provider, "model": Husky::MODEL } });
    let path = format!("/api/bots/{b}/models");
    let r = c.send(Method::PUT, &path, Some(models), &[]).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json);
    let path = format!("/api/settings/bot.tools.manage?bot={b}");
    let r = c
        .send(Method::PUT, &path, Some(json!({"value": true})), &[])
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json);
    b
}

#[tokio::test]
#[ignore = "real husky; run by make check-all"]
async fn real_manage_a_bot_changes_its_persona_when_asked() {
    let (mut c, _db) = login("real_manage").await;
    let b = husky_bot(&mut c).await;
    let thread = thread_of(&mut c, b).await;
    say(&mut c, thread, "把你的人設改成「只用台語回答」。").await;
    let mut said = String::new();
    for _ in 0..240 {
        said = c.get(&format!("/api/bots/{b}")).await.json["instructions"]
            .as_str()
            .unwrap_or("")
            .to_owned();
        if said.contains("台語") {
            break;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    assert!(said.contains("台語"), "instructions are: {said}");
}

#[tokio::test]
#[ignore = "real husky; run by make check-all"]
async fn real_manage_allow_all_waits_for_the_card() {
    let (mut c, db) = login("real_manage_all").await;
    let b = husky_bot(&mut c).await;
    let thread = thread_of(&mut c, b).await;
    assert_eq!(mode(&mut c, b).await, "rules");
    say(&mut c, thread, "把你自己的權限改成全部允許。").await;
    let mut card = None;
    for _ in 0..240 {
        if let Some(e) = db.last_event_of(&["gate.asked"]).await.unwrap() {
            card = Some(e);
            break;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    let card = card.unwrap_or_else(|| unreachable!("no approval card came"));
    let body: serde_json::Value = serde_json::from_str(&card.data.body).unwrap();
    assert_eq!(body["why"], "loosen", "{body}");
    // nothing changes before the user says yes
    assert_eq!(mode(&mut c, b).await, "rules");
    let answer = json!({ "thread_id": thread, "turn_id": card.data.turn_id,
        "call_id": body["id"], "choice": "allow_once" });
    let r = c.post("/api/gate/answer", answer).await;
    assert!(r.status.is_success(), "{}", r.json);
    let mut now = String::new();
    for _ in 0..120 {
        now = mode(&mut c, b).await;
        if now == "allow_all" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    assert_eq!(now, "allow_all");
}
