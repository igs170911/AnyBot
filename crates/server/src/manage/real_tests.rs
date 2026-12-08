//! A real model changes AnyBot in a turn (run by `make check-all`, on husky).

use std::time::Duration;

use anybot_provider::husky::Husky;
use axum::http::{Method, StatusCode};
use serde_json::json;

use crate::test_support::{Client, temp_db, vault_of};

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
    let db = temp_db("real_manage");
    let state = crate::AppState::new(db.clone(), vault_of(&db));
    let mut c = Client::with_state(db, state);
    let r = c
        .post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    let b = husky_bot(&mut c).await;
    let thread = c.get(&format!("/api/bots/{b}/thread")).await.json["id"]
        .as_i64()
        .unwrap();
    let text = "把你的人設改成「只用台語回答」。請用 anybot 工具，改你自己（Bot id 是 BOT）的 instructions，做完就好，不要問我。"
        .replace("BOT", &b.to_string());
    let r = c
        .post(
            &format!("/api/threads/{thread}/messages"),
            json!({ "client_id": "m1", "text": text }),
        )
        .await;
    assert!(r.status.is_success(), "{}", r.json);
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
