//! Tests of the Bot API.

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use crate::test_support::{Client, Reply};

async fn login(name: &str) -> Client {
    let mut c = Client::fresh(name);
    let r = c
        .post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    c
}

async fn send(c: &mut Client, m: Method, path: &str, b: Option<Value>) -> Reply {
    c.send(m, path, b, &[]).await
}

#[tokio::test]
async fn bots_need_login() {
    let mut c = Client::fresh("bots_login");
    assert_eq!(c.get("/api/bots").await.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn bot_crud() {
    let mut c = login("bot_crud").await;
    let r = c.get("/api/bot-templates").await;
    assert_eq!(r.json["templates"].as_array().map(Vec::len), Some(6));
    let r = c
        .post(
            "/api/bots",
            json!({"name": " 小研 ", "template": "research"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.json["name"], "小研");
    assert!(
        r.json["instructions"]
            .as_str()
            .is_some_and(|s| !s.is_empty())
    );
    let id = r.json["id"].as_i64().unwrap();
    // template tool toggles are stored as the Bot's own settings
    let s = c.get(&format!("/api/settings?bot={id}")).await;
    assert_eq!(
        s.json["settings"]["bot.tools.browser"],
        json!({"value": true, "source": "bot"})
    );
    assert_eq!(s.json["settings"]["bot.tools.files"]["source"], "builtin");
    // duplicate name, ignoring case
    let r = c.post("/api/bots", json!({"name": "小研"})).await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    assert_eq!(r.json["error"], "已經有叫 小研 的 Bot");
    let r = c
        .post("/api/bots", json!({"name": "x", "template": "nope"}))
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert_eq!(
        c.post("/api/bots", json!({"name": "  "})).await.status,
        StatusCode::BAD_REQUEST
    );
    // partial update keeps the other fields
    let path = format!("/api/bots/{id}");
    let r = send(
        &mut c,
        Method::PUT,
        &path,
        Some(json!({"instructions": "新的", "pinned": false})),
    )
    .await;
    assert_eq!(r.json["instructions"], "新的");
    assert_eq!(r.json["pinned"], false);
    assert_eq!(r.json["name"], "小研");
    let face = json!({"shape": "ghost", "accessory": null, "color": "#112233"});
    let r = send(&mut c, Method::PUT, &path, Some(json!({"face": face}))).await;
    assert_eq!(r.json["face"], face);
    let bad = json!({"face": {"shape": "cube", "color": "#112233"}});
    assert_eq!(
        send(&mut c, Method::PUT, &path, Some(bad)).await.status,
        StatusCode::BAD_REQUEST
    );
    let r = c.get("/api/bots").await;
    assert_eq!(r.json["bots"].as_array().map(Vec::len), Some(1));
    assert_eq!(c.get("/api/bots/999").await.status, StatusCode::NOT_FOUND);
    let kinds: Vec<String> =
        c.db.read_since(0, 100)
            .await
            .unwrap()
            .into_iter()
            .map(|e| e.data.kind)
            .collect();
    assert!(kinds.contains(&"bot.created".to_owned()) && kinds.contains(&"bot.changed".to_owned()));
}

#[tokio::test]
async fn deleted_bot_can_be_restored() {
    let mut c = login("bot_restore").await;
    let id = c.post("/api/bots", json!({"name": "Ann"})).await.json["id"]
        .as_i64()
        .unwrap();
    let r = send(&mut c, Method::DELETE, &format!("/api/bots/{id}"), None).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(c.get("/api/bots").await.json["bots"], json!([]));
    let r = c.get("/api/bots?deleted=true").await;
    assert_eq!(r.json["bots"][0]["deleted"], true);
    let r = send(&mut c, Method::DELETE, &format!("/api/bots/{id}"), None).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    let r = c.post(&format!("/api/bots/{id}/restore"), json!({})).await;
    assert_eq!(r.json["deleted"], false);
    assert_eq!(
        c.get("/api/bots").await.json["bots"]
            .as_array()
            .map(Vec::len),
        Some(1)
    );
    let kinds: Vec<String> =
        c.db.read_since(0, 100)
            .await
            .unwrap()
            .into_iter()
            .map(|e| e.data.kind)
            .collect();
    assert!(
        kinds.contains(&"bot.deleted".to_owned()) && kinds.contains(&"bot.restored".to_owned())
    );
}

#[tokio::test]
async fn at_most_three_fallbacks() {
    let mut c = login("bot_models").await;
    let p = c
        .post(
            "/api/providers",
            json!({"name": "p", "base_url": "http://127.0.0.1:1/v1"}),
        )
        .await
        .json["id"]
        .as_i64()
        .unwrap();
    c.db.record_provider_test(p, Some(vec!["m1".into(), "m2".into()]))
        .await
        .unwrap();
    let id = c.post("/api/bots", json!({"name": "Ann"})).await.json["id"]
        .as_i64()
        .unwrap();
    let path = format!("/api/bots/{id}/models");
    let m = |model: &str| json!({"provider_id": p, "model": model, "thinking": "deep"});
    let put = |body: Value| (path.clone(), body);
    let (pa, b) = put(json!({"main": m("m1"), "fallbacks": [m("m2"), m("m2"), m("m1")]}));
    let r = send(&mut c, Method::PUT, &pa, Some(b)).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.json["fallbacks"].as_array().map(Vec::len), Some(3));
    assert_eq!(
        c.get(&format!("/api/bots/{id}")).await.json["models"]["main"]["model"],
        "m1"
    );
    let (pa, b) = put(json!({"main": m("m1"), "fallbacks": [m("m2"), m("m2"), m("m1"), m("m1")]}));
    let r = send(&mut c, Method::PUT, &pa, Some(b)).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert_eq!(r.json["error"], "最多一個主要模型加三個備援");
    // unknown model, unknown service, fallbacks without main
    for b in [
        json!({"main": m("zzz")}),
        json!({"main": {"provider_id": 999, "model": "m1"}}),
        json!({"fallbacks": [m("m1")]}),
    ] {
        let r = send(&mut c, Method::PUT, &path, Some(b)).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST);
    }
    // nothing changed by the refused requests
    assert_eq!(
        c.get(&format!("/api/bots/{id}")).await.json["models"]["fallbacks"]
            .as_array()
            .map(Vec::len),
        Some(3)
    );
    let r = send(&mut c, Method::PUT, &path, Some(json!({"main": null}))).await;
    assert_eq!(r.json, json!({"main": null, "fallbacks": []}));
}

#[tokio::test]
async fn only_the_first_bot_starts_pinned() {
    let mut c = login("bot_first_pinned").await;
    let a = c.post("/api/bots", json!({"name": "甲"})).await;
    let b = c.post("/api/bots", json!({"name": "乙"})).await;
    assert_eq!(a.json["pinned"], true);
    assert_eq!(b.json["pinned"], false);
}

#[tokio::test]
async fn list_shows_last_line_of_each_bot() {
    let mut c = login("bot_last_line").await;
    let a = c.post("/api/bots", json!({"name": "甲"})).await;
    let id = a.json["id"].as_i64().unwrap();
    let t = c.post(&format!("/api/bots/{id}/threads"), json!({})).await;
    let mut e = anybot_store::NewEvent::new(
        "chat.user",
        "user",
        json!({"text": "嗨\n第二行"}).to_string(),
    );
    e.thread_id = t.json["id"].as_i64();
    c.db.append(e).await.unwrap();
    let l = c.get("/api/bots").await.json;
    assert_eq!(l["bots"][0]["last_line"], "嗨");
    assert!(l["bots"][0]["last_active_ms"].is_i64());
}
