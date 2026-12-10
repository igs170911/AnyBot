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

/// The Bots there are now, by id.
async fn bot_ids(c: &mut Client) -> Vec<i64> {
    let list = c.get("/api/bots").await.json;
    list["bots"]
        .as_array()
        .map(|a| a.iter().filter_map(|b| b["id"].as_i64()).collect())
        .unwrap_or_default()
}

#[tokio::test]
#[ignore = "real husky; run by make check-all"]
async fn real_manage_a_bot_that_may_make_bots_designs_one_with_the_skill() {
    let (mut c, db) = login("real_manage_design").await;
    anybot_skills::seed(&db).await.unwrap();
    let b = husky_bot(&mut c).await;
    let before = bot_ids(&mut c).await;
    let thread = thread_of(&mut c, b).await;
    say(
        &mut c,
        thread,
        "幫我做一隻新的 Bot：只負責把我給的文案改寫得更口語。它絕對不能發文、也不能寄信。結果直接在聊天裡回我就好，不用定時。這些就是全部需求，直接建。",
    )
    .await;
    let mut made = None;
    for _ in 0..480 {
        // a card to widen something is refused: the design must not need one
        if let Some(e) = db.last_event_of(&["gate.asked"]).await.unwrap() {
            let body: serde_json::Value = serde_json::from_str(&e.data.body).unwrap();
            let answer = json!({ "thread_id": thread, "turn_id": e.data.turn_id,
                "call_id": body["id"], "choice": "deny" });
            let _ = c.post("/api/gate/answer", answer).await;
        }
        let new: Vec<i64> = bot_ids(&mut c)
            .await
            .into_iter()
            .filter(|id| !before.contains(id))
            .collect();
        if let Some(id) = new.first() {
            let bot = c.get(&format!("/api/bots/{id}")).await.json;
            if bot["instructions"]
                .as_str()
                .is_some_and(|s| s.contains("發文"))
            {
                made = Some((*id, bot));
                break;
            }
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    let Some((id, bot)) = made else {
        let page = c.get(&format!("/api/threads/{thread}/messages")).await.json;
        unreachable!("no Bot with a persona was made; the chat: {page}");
    };
    let persona = bot["instructions"].as_str().unwrap_or("");
    // it read the design steps first
    let skill = db.skill_by_name("bot-designer").await.unwrap().unwrap();
    assert!(
        skill.uses >= 1,
        "the skill was not used; persona: {persona}"
    );
    // the persona says what it does not do
    assert!(persona.contains("寄信"), "{persona}");
    // and the new Bot cannot change AnyBot
    let path = format!("/api/settings/bot.tools.manage?bot={id}");
    assert_eq!(c.get(&path).await.json["value"], json!(false));
}
