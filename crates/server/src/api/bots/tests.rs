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

// FR-prov-7, FR-bot-15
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
    c.db.record_provider_test(p, Some(vec!["m1".into(), "m2".into()]), None)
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
async fn a_new_bot_is_never_pinned() {
    // 使用者 12-04: neither the first Bot nor later ones are pinned on creation
    let mut c = login("bot_first_pinned").await;
    let a = c.post("/api/bots", json!({"name": "甲"})).await;
    let b = c.post("/api/bots", json!({"name": "乙"})).await;
    assert_eq!(a.json["pinned"], false);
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

#[tokio::test]
async fn the_list_says_which_conversation_of_a_bot_waits() {
    let mut c = login("bot_waiting").await;
    let id = bot(&mut c, "甲").await;
    let other = bot(&mut c, "乙").await;
    let t = c.post(&format!("/api/bots/{id}/threads"), json!({})).await;
    for (kind, body) in [
        ("chat.user", json!({"text": "做吧"})),
        ("turn.started", json!({})),
        ("gate.asked", json!({"id": "x"})),
    ] {
        let mut e = anybot_store::NewEvent::new(kind, "bot", body.to_string());
        e.bot_id = Some(id);
        e.thread_id = t.json["id"].as_i64();
        e.turn_id = Some(1);
        c.db.append(e).await.unwrap();
    }
    // a newer conversation does not hide the one that waits
    c.post(&format!("/api/bots/{id}/threads"), json!({})).await;
    let l = c.get("/api/bots").await.json;
    let state = |want: i64| {
        l["bots"]
            .as_array()
            .unwrap()
            .iter()
            .find(|b| b["id"] == want)
            .unwrap()["state"]
            .clone()
    };
    let want = json!({ "need": "waiting", "thread_id": t.json["id"] });
    assert_eq!(state(id), want);
    assert_eq!(state(other), Value::Null);
}

async fn bot(c: &mut Client, name: &str) -> i64 {
    let r = c.post("/api/bots", json!({"name": name})).await;
    r.json["id"].as_i64().unwrap()
}

#[tokio::test]
async fn group_chat_needs_two_bots_and_lists_members() {
    let mut c = login("group_create").await;
    let a = bot(&mut c, "A").await;
    let r = c.post("/api/bots", json!({"kind": "group"})).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert_eq!(r.json["error"], "至少要有 2 個 Bot 才能建群組聊天");
    let b = bot(&mut c, "B").await;
    let d = bot(&mut c, "C").await;
    let e = bot(&mut c, "D").await;
    let r = c.post("/api/bots", json!({"kind": "group"})).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(
        (r.json["kind"].as_str(), r.json["name"].as_str()),
        (Some("group"), Some("群組聊天"))
    );
    assert_eq!(r.json["members"], json!([a, b, d]));
    let g = r.json["id"].as_i64().unwrap();
    let r = send(
        &mut c,
        Method::PUT,
        &format!("/api/bots/{g}/members"),
        Some(json!({"members": [e, a]})),
    )
    .await;
    assert_eq!(r.json["members"], json!([e, a]));
    let list = c.get("/api/bots").await;
    let row = list.json["bots"]
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["id"] == g)
        .unwrap()
        .clone();
    assert_eq!(row["members"], json!([e, a]));
    // groups have no model of their own
    let r = send(
        &mut c,
        Method::PUT,
        &format!("/api/bots/{g}/models"),
        Some(json!({"main": null})),
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn group_members_cannot_be_groups_or_deleted_bots() {
    let mut c = login("group_members").await;
    let a = bot(&mut c, "A").await;
    let b = bot(&mut c, "B").await;
    let g = c.post("/api/bots", json!({"kind": "group"})).await.json["id"]
        .as_i64()
        .unwrap();
    let path = format!("/api/bots/{g}/members");
    let r = send(&mut c, Method::PUT, &path, Some(json!({"members": [a, g]}))).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    let gone = bot(&mut c, "Gone").await;
    send(&mut c, Method::DELETE, &format!("/api/bots/{gone}"), None).await;
    let r = send(
        &mut c,
        Method::PUT,
        &path,
        Some(json!({"members": [a, gone]})),
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    let r = send(
        &mut c,
        Method::PUT,
        &format!("/api/bots/{a}/members"),
        Some(json!({"members": [b]})),
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
}

// FR-prov-4
#[tokio::test]
async fn a_typed_model_is_taken_when_the_service_gives_no_list() {
    let mut c = login("bot_typed_model").await;
    let p = c
        .post(
            "/api/providers",
            json!({"name": "p", "base_url": "http://127.0.0.1:1/v1"}),
        )
        .await
        .json["id"]
        .as_i64()
        .unwrap();
    let id = c.post("/api/bots", json!({"name": "Ann"})).await.json["id"]
        .as_i64()
        .unwrap();
    let path = format!("/api/bots/{id}/models");
    let typed = json!({"main": {"provider_id": p, "model": "my-own", "thinking": "auto"}});
    // never tested: no list, so the typed name goes through
    let r = send(&mut c, Method::PUT, &path, Some(typed.clone())).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    // a list from a good test is checked again ...
    c.db.record_provider_test(p, Some(vec!["m1".into()]), None)
        .await
        .unwrap();
    let r = send(&mut c, Method::PUT, &path, Some(typed.clone())).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    // ... until a later test fails: then there is no list to go by
    c.db.record_provider_test(p, None, Some("連不上這個服務"))
        .await
        .unwrap();
    let r = send(&mut c, Method::PUT, &path, Some(typed)).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    assert_eq!(r.json["main"]["model"], "my-own");
}

#[tokio::test]
async fn layered_faces_are_validated_and_kept() {
    let mut c = login("layered_faces").await;
    let r = c
        .post("/api/bots", json!({"name": "臉", "template": "blank"}))
        .await;
    let path = format!("/api/bots/{}", r.json["id"].as_i64().unwrap());
    let layered = json!({
        "shape": "ghost", "accessory": null, "color": "#112233", "alpha": 60,
        "pattern": {"kind": "camo"}, "eyes": "star", "mouth": "grin",
        "worn": {"head": {"item": "capback", "c1": "#1d1a17"}, "hand": {"item": "skate"}}
    });
    let r = send(&mut c, Method::PUT, &path, Some(json!({"face": layered}))).await;
    assert_eq!(r.json["face"], layered);
    assert_eq!(c.get(&path).await.json["face"], layered);
    for bad in [
        json!({"worn": {"head": {"item": "skate"}}}),
        json!({"eyes": "laser"}),
        json!({"alpha": 0}),
    ] {
        let mut f = layered.clone();
        if let (Some(o), Some(b)) = (f.as_object_mut(), bad.as_object()) {
            o.extend(b.clone());
        }
        let r = send(&mut c, Method::PUT, &path, Some(json!({"face": f}))).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST);
    }
}

// FR-bot-7, FR-bot-8, FR-bot-9, FR-bot-6
#[tokio::test]
async fn a_bot_can_be_copied_exported_and_imported() {
    let mut c = login("bot_pack").await;
    let id = bot(&mut c, "小研").await;
    let p = send(
        &mut c,
        Method::PUT,
        &format!("/api/settings/bot.permission_mode?bot={id}"),
        Some(json!({"value": "allow_all"})),
    )
    .await;
    assert_eq!(p.status, StatusCode::OK);
    let r = send(&mut c, Method::POST, &format!("/api/bots/{id}/copy"), None).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.json["name"], "小研（副本）");
    let copy = r.json["id"].as_i64().unwrap();
    let m = c
        .get(&format!("/api/settings/bot.permission_mode?bot={copy}"))
        .await;
    assert_eq!(m.json["value"], "allow_all");
    let file = c.get(&format!("/api/bots/{id}/export")).await;
    assert_eq!(file.status, StatusCode::OK);
    assert_eq!(file.json["anybot"], 1);
    let text = file.json.to_string();
    assert!(!text.contains("key_secret"));
    let r = send(
        &mut c,
        Method::POST,
        "/api/bots/import",
        Some(file.json.clone()),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.json["name"], "小研（2）");
    let new = r.json["id"].as_i64().unwrap();
    let m = c
        .get(&format!("/api/settings/bot.permission_mode?bot={new}"))
        .await;
    assert_eq!(m.json["value"], "rules");
    // a file out of range or of another kind is refused
    let mut bad = file.json.clone();
    bad["settings"]["bot.max_steps"] = json!(0);
    let r = send(&mut c, Method::POST, "/api/bots/import", Some(bad)).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    let r = send(
        &mut c,
        Method::POST,
        "/api/bots/import",
        Some(json!({"hello": 1})),
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
}

// FR-bot-14
#[tokio::test]
async fn bot_text_out_of_range_is_refused_on_create_and_edit() {
    let mut c = login("bot_text_limits").await;
    let too_long = "n".repeat(anybot_core::NAME_MAX + 1);
    let r = c.post("/api/bots", json!({"name": too_long})).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert_eq!(r.json["code"], "bot_name_length");
    let id = bot(&mut c, "ok").await;
    let cases = [
        (json!({"name": ""}), "bot_name_length"),
        (json!({"name": too_long}), "bot_name_length"),
        (
            json!({"description": "d".repeat(anybot_core::DESCRIPTION_MAX + 1)}),
            "desc_long",
        ),
        (
            json!({"instructions": "i".repeat(anybot_core::INSTRUCTIONS_MAX + 1)}),
            "instructions_long",
        ),
    ];
    for (body, code) in cases {
        let r = send(&mut c, Method::PUT, &format!("/api/bots/{id}"), Some(body)).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{code}");
        assert_eq!(r.json["code"], code);
    }
    let r = send(
        &mut c,
        Method::PUT,
        &format!("/api/bots/{id}"),
        Some(json!({"name": "n".repeat(anybot_core::NAME_MAX)})),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
}
