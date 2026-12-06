//! Tests of the settings API.

use axum::http::{Method, StatusCode};
use serde_json::json;

use crate::test_support::Client;

async fn login(name: &str) -> Client {
    let mut c = Client::fresh(name);
    let r = c
        .post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    c
}

async fn put(c: &mut Client, key: &str, value: serde_json::Value) -> crate::test_support::Reply {
    c.send(
        Method::PUT,
        &format!("/api/settings/{key}"),
        Some(json!({ "value": value })),
        &[],
    )
    .await
}

#[tokio::test]
async fn settings_need_login() {
    let mut c = Client::fresh("settings_login");
    assert_eq!(
        c.get("/api/settings/appearance.theme").await.status,
        StatusCode::UNAUTHORIZED
    );
}

// FR-set-9
#[tokio::test]
async fn setting_default_then_device_value() {
    let mut a = login("settings_device").await;
    let r = a.get("/api/settings/appearance.theme").await;
    assert_eq!(r.json, json!({"value": "system", "source": "builtin"}));
    let r = put(&mut a, "appearance.theme", json!("dark")).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.json, json!({"value": "dark", "source": "device"}));
    // another device still sees the default
    let mut b = a.another();
    let r = b
        .post("/api/auth/login", json!({"password": "longenough"}))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    let r = b.get("/api/settings/appearance.theme").await;
    assert_eq!(r.json, json!({"value": "system", "source": "builtin"}));
}

#[tokio::test]
async fn setting_rejects_bad_value_and_key() {
    let mut a = login("settings_bad").await;
    let r = put(&mut a, "appearance.theme", json!("purple")).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert_eq!(r.json["error"], "只能選：light、dark、system");
    assert_eq!(
        put(&mut a, "nope", json!(1)).await.status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        put(&mut a, "bot.max_steps", json!(5)).await.status,
        StatusCode::BAD_REQUEST
    );
}

// FR-set-14
/// A time zone only from the list: a misspelt one is refused with its code.
#[tokio::test]
async fn a_misspelt_time_zone_is_refused() {
    let mut a = login("settings_tz").await;
    let r = put(&mut a, "system.timezone", json!("Asia/Taipe")).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert_eq!(r.json["code"], "setting_bad_timezone");
    let r = put(&mut a, "system.timezone", json!("Asia/Taipei")).await;
    assert_eq!(r.json, json!({"value": "Asia/Taipei", "source": "system"}));
}

#[tokio::test]
async fn system_setting_is_shared() {
    let mut a = login("settings_system").await;
    let r = put(&mut a, "files.max_mb", json!(20)).await;
    assert_eq!(r.json, json!({"value": 20, "source": "system"}));
    let r = put(&mut a, "files.max_mb", json!(0)).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
}

// FR-set-7
#[tokio::test]
async fn bot_settings_by_bot_and_default() {
    let mut a = login("settings_bot").await;
    let bot =
        a.db.create_bot(anybot_store::NewBot {
            name: "Ann".into(),
            description: String::new(),
            instructions: String::new(),
            face: anybot_core::face_from_name("Ann"),
            pinned: true,
            sort: None,
            group_id: None,
        })
        .await
        .unwrap();
    let path = |key: &str, who: &str| format!("/api/settings/{key}?bot={who}");
    let id = bot.id.to_string();
    let put_to = |who: String, v: serde_json::Value| {
        let p = path("bot.max_steps", &who);
        (p, json!({ "value": v }))
    };
    let (p, body) = put_to("default".into(), json!(5));
    assert_eq!(
        a.send(Method::PUT, &p, Some(body), &[]).await.json,
        json!({"value": 5, "source": "default"})
    );
    let r = a.get(&path("bot.max_steps", &id)).await;
    assert_eq!(r.json, json!({"value": 5, "source": "default"}));
    let (p, body) = put_to(id.clone(), json!(2));
    let r = a.send(Method::PUT, &p, Some(body), &[]).await;
    assert_eq!(r.json, json!({"value": 2, "source": "bot"}));
    let r = a.get(&format!("/api/settings?bot={id}")).await;
    assert_eq!(r.json["settings"]["bot.max_steps"]["source"], "bot");
    assert_eq!(r.json["settings"]["bot.permission_mode"]["value"], "rules");
    let r = a
        .send(Method::DELETE, &path("bot.max_steps", &id), None, &[])
        .await;
    assert_eq!(r.json, json!({"value": 5, "source": "default"}));
    assert_eq!(
        a.get("/api/settings?bot=999").await.status,
        StatusCode::NOT_FOUND
    );
    let (p, body) = put_to(id, json!(0));
    assert_eq!(
        a.send(Method::PUT, &p, Some(body), &[]).await.status,
        StatusCode::BAD_REQUEST
    );
}

// FR-bot-21, NFR-bot-2
/// NFR-bot-2, HTTP side: every setting refuses what the registry says it must.
#[tokio::test]
async fn the_api_refuses_every_out_of_range_value_of_every_setting() {
    use anybot_core::{SETTINGS, Scope};
    let mut c = login("settings_refuse_all").await;
    let made = c.post("/api/bots", json!({"name": "Z"})).await;
    let bot = made.json["id"].as_i64().unwrap();
    for d in SETTINGS {
        let path = match d.scope {
            Scope::Bot => format!("/api/settings/{}?bot={bot}", d.key),
            _ => format!("/api/settings/{}", d.key),
        };
        for bad in d.refused_values() {
            let r = c
                .send(Method::PUT, &path, Some(json!({ "value": bad })), &[])
                .await;
            assert_eq!(r.status, StatusCode::BAD_REQUEST, "{} took {bad}", d.key);
        }
        let now = c.get(&path).await;
        assert_eq!(now.json["source"], "builtin", "{}", d.key);
    }
}

// FR-set-6
#[tokio::test]
async fn every_change_and_reset_sends_a_setting_changed_event_for_the_other_tabs() {
    let mut c = login("setting_event").await;
    let r = put(&mut c, "appearance.theme", json!("dark")).await;
    assert_eq!(r.status, StatusCode::OK);
    let b = c.post("/api/bots", json!({"name": "同步"})).await;
    let id = b.json["id"].as_i64().unwrap();
    let url = format!("/api/settings/bot.max_steps?bot={id}");
    c.send(Method::PUT, &url, Some(json!({"value": 5})), &[])
        .await;
    c.send(Method::DELETE, &url, None, &[]).await;
    let events = c.db.read_since(0, 1000).await.unwrap();
    let changes: Vec<_> = events
        .iter()
        .filter(|e| e.data.kind == "setting.changed")
        .map(|e| serde_json::from_str::<serde_json::Value>(&e.data.body).unwrap())
        .collect();
    assert_eq!(changes.len(), 3);
    assert_eq!(changes[0]["key"], "appearance.theme");
    assert_eq!(changes[1]["scope"], "bot");
    assert_eq!(changes[1]["owner"], id.to_string());
    assert_eq!(changes[2]["after"], serde_json::Value::Null);
}
