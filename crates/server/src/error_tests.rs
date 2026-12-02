//! Tests of how errors become HTTP answers: status, `{error, code, params}` body, headers.

use anybot_store::Error as Store;
use axum::body::to_bytes;
use serde_json::{Value, json};

use super::*;

async fn answer(e: ApiError) -> (StatusCode, axum::http::HeaderMap, Value) {
    let res = e.into_response();
    let (status, headers) = (res.status(), res.headers().clone());
    let bytes = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    (status, headers, serde_json::from_slice(&bytes).unwrap())
}

#[tokio::test]
async fn a_plain_message_has_no_code_and_no_params() {
    let (status, _, body) = answer(ApiError::bad_request("nope")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body, json!({"error": "nope"}));
    let (status, _, body) = answer(ApiError::conflict("taken")).await;
    assert_eq!(
        (status, body["error"].as_str()),
        (StatusCode::CONFLICT, Some("taken"))
    );
}

#[tokio::test]
async fn a_coded_error_carries_the_chinese_text_the_code_and_empty_params() {
    let (status, _, body) = answer(ApiError::internal()).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(
        body,
        json!({"error": "伺服器發生錯誤", "code": "internal", "params": {}})
    );
    let (status, _, body) = answer(ApiError::unauthorized()).await;
    assert_eq!(
        (status, body["code"].as_str()),
        (StatusCode::UNAUTHORIZED, Some("unauthorized"))
    );
}

#[tokio::test]
async fn the_shortcuts_pick_their_status() {
    for (e, want) in [
        (ApiError::bad("internal"), StatusCode::BAD_REQUEST),
        (ApiError::clash("internal"), StatusCode::CONFLICT),
        (ApiError::missing("internal"), StatusCode::NOT_FOUND),
    ] {
        assert_eq!(answer(e).await.0, want);
    }
}

#[tokio::test]
async fn parameters_fill_the_text_and_travel_to_the_web() {
    let e = ApiError::clash("bot_name_taken").with(&[("name", "小研")]);
    let (_, _, body) = answer(e).await;
    assert_eq!(body["error"], "已經有叫 小研 的 Bot");
    assert_eq!(body["params"], json!({"name": "小研"}));
}

#[tokio::test]
async fn a_parameter_that_is_itself_coded_is_written_out_in_the_text_but_sent_as_it_is() {
    let inner = anybot_core::coded("internal", &[]);
    let e = ApiError::bad("bot_name_taken").with(&[("name", &inner)]);
    let (_, _, body) = answer(e).await;
    assert_eq!(body["error"], "已經有叫 伺服器發生錯誤 的 Bot");
    assert_eq!(body["params"]["name"], inner);
}

#[tokio::test]
async fn params_on_an_uncoded_error_are_kept_for_the_web_but_the_text_is_untouched() {
    let (_, _, body) = answer(ApiError::bad_request("plain").with(&[("a", "b")])).await;
    assert_eq!(body["error"], "plain");
    assert!(body.get("code").is_none());
}

#[tokio::test]
async fn a_locked_answer_says_how_long_in_the_body_the_text_and_retry_after() {
    let (status, headers, body) = answer(ApiError::locked(42)).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(headers[header::RETRY_AFTER], "42");
    assert_eq!(body["retry_after_secs"], 42);
    assert_eq!(body["error"], "錯誤次數太多，請 42 秒後再試");
    assert_eq!(body["params"], json!({"seconds": "42"}));
}

#[tokio::test]
async fn coded_strings_become_coded_errors_and_other_text_passes_through() {
    let coded = anybot_core::coded("bot_name_taken", &[("name", "A")]);
    let (status, _, body) = answer(ApiError::from_coded(StatusCode::CONFLICT, &coded)).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["code"], "bot_name_taken");
    assert_eq!(body["params"], json!({"name": "A"}));
    let (status, _, body) = answer(ApiError::from_coded(
        StatusCode::BAD_GATEWAY,
        "upstream said no",
    ))
    .await;
    assert_eq!(
        (status, body["error"].as_str()),
        (StatusCode::BAD_GATEWAY, Some("upstream said no"))
    );
}

#[tokio::test]
async fn store_errors_the_user_can_fix_get_their_own_status_and_code() {
    let cases: Vec<(Store, StatusCode, &str)> = vec![
        (
            Store::NoSuchSecret(1),
            StatusCode::NOT_FOUND,
            "not_found_secret",
        ),
        (Store::NoSuchBot(1), StatusCode::NOT_FOUND, "not_found_bot"),
        (
            Store::NoSuchGroup(1),
            StatusCode::NOT_FOUND,
            "not_found_group",
        ),
        (
            Store::NoSuchProvider(7),
            StatusCode::BAD_REQUEST,
            "no_such_provider",
        ),
        (
            Store::BotNameTaken("A".into()),
            StatusCode::CONFLICT,
            "bot_name_taken",
        ),
        (
            Store::TooManyModels,
            StatusCode::BAD_REQUEST,
            "too_many_models",
        ),
        (
            Store::ProviderInUse(vec!["a".into()]),
            StatusCode::CONFLICT,
            "provider_in_use",
        ),
        (
            Store::BadPack("pack_version"),
            StatusCode::BAD_REQUEST,
            "pack_version",
        ),
        (
            Store::BadBotText("bot_name_empty"),
            StatusCode::BAD_REQUEST,
            "bot_name_empty",
        ),
        (Store::BadTitle, StatusCode::BAD_REQUEST, "bad_title"),
        (
            Store::BadGroupName,
            StatusCode::BAD_REQUEST,
            "bad_group_name",
        ),
        (
            Store::GroupNameTaken,
            StatusCode::CONFLICT,
            "group_name_taken",
        ),
        (
            Store::GroupTooSmall,
            StatusCode::BAD_REQUEST,
            "group_too_small",
        ),
        (Store::BadMembers, StatusCode::BAD_REQUEST, "bad_members"),
        (
            Store::BadAttachment,
            StatusCode::BAD_REQUEST,
            "attachment_id_bad",
        ),
        (
            Store::BadTarget("x".into()),
            StatusCode::BAD_REQUEST,
            "bad_target",
        ),
    ];
    for (e, want_status, want_code) in cases {
        let (status, _, body) = answer(ApiError::from(e)).await;
        assert_eq!(
            (status, body["code"].as_str()),
            (want_status, Some(want_code))
        );
    }
}

#[tokio::test]
async fn store_error_parameters_reach_the_text() {
    let (_, _, body) = answer(Store::NoSuchProvider(7).into()).await;
    assert_eq!(body["params"], json!({"id": "7"}));
    let (_, _, body) = answer(Store::ProviderInUse(vec!["甲".into(), "乙".into()]).into()).await;
    assert_eq!(body["params"], json!({"bots": "甲、乙"}));
}

#[tokio::test]
async fn secret_and_key_errors_explain_themselves_without_a_value() {
    let coded = anybot_core::coded("bot_name_taken", &[("name", "k")]);
    let (status, _, body) = answer(Store::MasterKey(coded.clone()).into()).await;
    assert_eq!(
        (status, body["code"].as_str()),
        (StatusCode::INTERNAL_SERVER_ERROR, Some("bot_name_taken"))
    );
    let (status, _, _) = answer(Store::BadSecret(coded.clone()).into()).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _, _) = answer(Store::SecretInUse(coded).into()).await;
    assert_eq!(status, StatusCode::CONFLICT);
    let (status, _, body) = answer(Store::SecretUnreadable(5).into()).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(
        (body["code"].as_str(), &body["params"]),
        (Some("secret_unreadable"), &json!({"id": "5"}))
    );
}

#[tokio::test]
async fn a_refused_setting_value_is_a_400_with_the_range() {
    let e = anybot_core::SettingError::OutOfRange { min: 1, max: 9 };
    let (status, _, body) = answer(Store::Setting(e).into()).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["code"], "setting_range");
    assert_eq!(body["error"], "超出範圍：1～9");
}

#[tokio::test]
async fn any_other_store_failure_is_an_internal_error_that_leaks_nothing() {
    let (status, _, body) = answer(Store::WriterGone.into()).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(body["code"], "internal");
    assert!(!body.to_string().contains("writer"));
}
