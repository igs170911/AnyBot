//! Tests of setting a Bot's main model and fallbacks: the view, the limits and each refusal's code.

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use super::*;
use crate::test_support::{Client, Reply};

async fn login(name: &str) -> Client {
    let mut c = Client::fresh(name);
    let r = c
        .post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    c
}

async fn provider(c: &mut Client, name: &str, models: Option<&[&str]>) -> i64 {
    let body = json!({"name": name, "base_url": "http://127.0.0.1:1/v1"});
    let id = c.post("/api/providers", body).await.json["id"]
        .as_i64()
        .unwrap();
    if let Some(list) = models {
        let list = list.iter().map(ToString::to_string).collect();
        c.db.record_provider_test(id, Some(list), None)
            .await
            .unwrap();
    }
    id
}

async fn bot(c: &mut Client, name: &str) -> i64 {
    c.post("/api/bots", json!({"name": name})).await.json["id"]
        .as_i64()
        .unwrap()
}

async fn put(c: &mut Client, bot: i64, body: Value) -> Reply {
    c.send(
        Method::PUT,
        &format!("/api/bots/{bot}/models"),
        Some(body),
        &[],
    )
    .await
}

fn entry(p: i64, model: &str) -> Value {
    json!({"provider_id": p, "model": model})
}

fn row(rank: i64, model: &str, thinking: &str) -> BotModel {
    BotModel {
        rank,
        provider_id: 1,
        model: model.into(),
        thinking: thinking.into(),
    }
}

#[test]
fn the_view_puts_rank_zero_as_main_and_the_rest_as_fallbacks_in_order() {
    let view = models_view(&[row(2, "c", "auto"), row(0, "a", "deep"), row(1, "b", "off")]);
    assert_eq!(
        view["main"],
        json!({"provider_id": 1, "model": "a", "thinking": "deep"})
    );
    let fallbacks: Vec<&str> = view["fallbacks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["model"].as_str().unwrap())
        .collect();
    assert_eq!(fallbacks, ["c", "b"], "the order the rows came in");
}

#[test]
fn no_models_is_a_null_main_and_no_fallbacks() {
    assert_eq!(models_view(&[]), json!({"main": null, "fallbacks": []}));
}

#[tokio::test]
async fn thinking_defaults_to_auto_and_the_saved_models_come_back() {
    let mut c = login("models-default").await;
    let p = provider(&mut c, "p", None).await;
    let b = bot(&mut c, "Ann").await;
    let r = put(&mut c, b, json!({"main": entry(p, "m1")})).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    assert_eq!(
        r.json["main"],
        json!({"provider_id": p, "model": "m1", "thinking": "auto"})
    );
    assert_eq!(r.json["fallbacks"], json!([]));
}

#[tokio::test]
async fn a_new_list_replaces_the_old_one_wholly() {
    let mut c = login("models-replace").await;
    let p = provider(&mut c, "p", None).await;
    let b = bot(&mut c, "Ann").await;
    put(
        &mut c,
        b,
        json!({"main": entry(p, "a"), "fallbacks": [entry(p, "b"), entry(p, "c")]}),
    )
    .await;
    let r = put(
        &mut c,
        b,
        json!({"main": entry(p, "z"), "fallbacks": [entry(p, "y")]}),
    )
    .await;
    let names: Vec<&str> = r.json["fallbacks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["model"].as_str().unwrap())
        .collect();
    assert_eq!(
        (r.json["main"]["model"].as_str(), names),
        (Some("z"), vec!["y"])
    );
}

// FR-prov-7
#[tokio::test]
async fn fallbacks_without_a_main_and_more_than_three_fallbacks_have_their_own_codes() {
    let mut c = login("models-limits").await;
    let p = provider(&mut c, "p", None).await;
    let b = bot(&mut c, "Ann").await;
    let r = put(&mut c, b, json!({"fallbacks": [entry(p, "a")]})).await;
    assert_eq!(
        (r.status, r.json["code"].as_str()),
        (StatusCode::BAD_REQUEST, Some("fallback_needs_main"))
    );
    let four = json!([entry(p, "a"), entry(p, "a"), entry(p, "a"), entry(p, "a")]);
    let r = put(&mut c, b, json!({"main": entry(p, "a"), "fallbacks": four})).await;
    assert_eq!(
        (r.status, r.json["code"].as_str()),
        (StatusCode::BAD_REQUEST, Some("too_many_models"))
    );
}

#[tokio::test]
async fn an_empty_model_name_or_an_unknown_thinking_level_is_refused_before_the_service_is_asked() {
    let mut c = login("models-entry").await;
    let p = provider(&mut c, "p", None).await;
    let b = bot(&mut c, "Ann").await;
    let r = put(&mut c, b, json!({"main": entry(p, "  ")})).await;
    assert_eq!(r.json["code"], "pick_model");
    let r = put(
        &mut c,
        b,
        json!({"main": {"provider_id": p, "model": "m", "thinking": "extreme"}}),
    )
    .await;
    assert_eq!(r.json["code"], "bad_thinking");
}

#[tokio::test]
async fn an_unknown_service_is_named_in_the_error() {
    let mut c = login("models-no-service").await;
    let b = bot(&mut c, "Ann").await;
    let r = put(&mut c, b, json!({"main": entry(999, "m")})).await;
    assert_eq!(
        (r.status, r.json["code"].as_str()),
        (StatusCode::BAD_REQUEST, Some("not_found_provider"))
    );
}

// FR-bot-15
#[tokio::test]
async fn a_model_missing_from_the_services_list_names_both_the_service_and_the_model() {
    let mut c = login("models-not-listed").await;
    let p = provider(&mut c, "我的服務", Some(&["m1"])).await;
    let b = bot(&mut c, "Ann").await;
    let r = put(
        &mut c,
        b,
        json!({"main": entry(p, "m1"), "fallbacks": [entry(p, "zzz")]}),
    )
    .await;
    assert_eq!(
        (r.status, r.json["code"].as_str()),
        (StatusCode::BAD_REQUEST, Some("provider_no_model"))
    );
    assert_eq!(
        r.json["params"],
        json!({"provider": "我的服務", "model": "zzz"})
    );
    assert_eq!(
        c.get(&format!("/api/bots/{b}")).await.json["models"]["main"],
        Value::Null,
        "nothing was saved"
    );
}

#[tokio::test]
async fn a_group_has_no_model_and_an_unknown_bot_is_not_found() {
    let mut c = login("models-group").await;
    let p = provider(&mut c, "p", None).await;
    bot(&mut c, "A").await;
    bot(&mut c, "B").await;
    let g = c.post("/api/bots", json!({"kind": "group"})).await.json["id"]
        .as_i64()
        .unwrap();
    let r = put(&mut c, g, json!({"main": entry(p, "m")})).await;
    assert_eq!(
        (r.status, r.json["code"].as_str()),
        (StatusCode::BAD_REQUEST, Some("group_no_model"))
    );
    let r = put(&mut c, 12345, json!({"main": entry(p, "m")})).await;
    assert_eq!(
        (r.status, r.json["code"].as_str()),
        (StatusCode::NOT_FOUND, Some("not_found_bot"))
    );
}
