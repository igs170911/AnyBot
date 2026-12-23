//! Tests of the session cookie and of turning it back into a device.

use axum::http::HeaderValue;
use serde_json::json;

use super::*;
use crate::test_support::{temp_db, vault_of};

fn headers(cookies: &[&str]) -> HeaderMap {
    let mut h = HeaderMap::new();
    for c in cookies {
        h.append(header::COOKIE, HeaderValue::from_str(c).unwrap());
    }
    h
}

fn state(name: &str) -> AppState {
    let db = temp_db(name);
    AppState::new(db.clone(), vault_of(&db))
}

#[test]
fn the_token_is_found_among_other_cookies_and_on_any_cookie_line() {
    assert_eq!(
        token_from_headers(&headers(&["a=1; anybot_session=tok; b=2"])).as_deref(),
        Some("tok")
    );
    assert_eq!(
        token_from_headers(&headers(&["a=1", "anybot_session=second"])).as_deref(),
        Some("second")
    );
    assert_eq!(
        token_from_headers(&headers(&["  anybot_session=spaced"])).as_deref(),
        Some("spaced")
    );
}

#[test]
fn a_missing_empty_or_look_alike_cookie_is_no_token() {
    assert_eq!(token_from_headers(&HeaderMap::new()), None);
    assert_eq!(token_from_headers(&headers(&["anybot_session="])), None);
    assert_eq!(token_from_headers(&headers(&["my_anybot_session=x"])), None);
    assert_eq!(token_from_headers(&headers(&["anybot_session2=x"])), None);
}

// NFR-sys-13
#[test]
fn the_cookie_is_http_only_strict_and_lasts_ten_years_and_clearing_ends_it_now() {
    let set = set_cookie("abc", false);
    assert!(!set.contains("Secure"), "{set}");
    assert!(set_cookie("abc", true).ends_with("; Secure"));
    assert!(set.starts_with("anybot_session=abc;"), "{set}");
    for part in ["HttpOnly", "SameSite=Strict", "Path=/", "Max-Age=315360000"] {
        assert!(set.contains(part), "{set}");
    }
    let clear = clear_cookie();
    assert!(clear.starts_with("anybot_session=;"), "{clear}");
    assert!(clear.contains("Max-Age=0") && clear.contains("HttpOnly"));
}

#[tokio::test]
async fn a_started_session_is_a_device_found_again_by_its_token_only() {
    let s = state("session-start");
    let mut h = HeaderMap::new();
    h.insert(header::USER_AGENT, HeaderValue::from_static("Firefox/130"));
    let (id, token) = start_session(&s, &h, "  我的筆電 ").await.unwrap();
    assert_eq!((id.len(), token.len()), (16, 64));
    let with = |t: &str| headers(&[&format!("anybot_session={t}")]);
    let device = current_device(&s, &with(&token), None)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        (
            device.id.as_str(),
            device.name.as_str(),
            device.user_agent.as_str()
        ),
        (id.as_str(), "我的筆電", "Firefox/130")
    );
    assert!(
        current_device(&s, &with("wrong"), None)
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        current_device(&s, &HeaderMap::new(), None)
            .await
            .unwrap()
            .is_none()
    );
    // only a hash is stored: the token itself is not in the database
    assert!(
        s.db()
            .device_by_token(&token, None)
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn a_blank_device_name_gets_the_default_and_every_session_gets_its_own_token() {
    let s = state("session-default-name");
    let (a, ta) = start_session(&s, &HeaderMap::new(), "   ").await.unwrap();
    let (b, tb) = start_session(&s, &HeaderMap::new(), "").await.unwrap();
    assert_ne!((&a, &ta), (&b, &tb));
    let want = anybot_core::text(anybot_core::Lang::ZhTw, "default.device_name");
    let names: Vec<String> = s
        .db()
        .list_devices()
        .await
        .unwrap()
        .into_iter()
        .map(|d| d.name)
        .collect();
    assert_eq!(names, [want, want]);
}

#[tokio::test]
async fn a_revoked_device_is_no_longer_found() {
    let s = state("session-revoked");
    let (id, token) = start_session(&s, &HeaderMap::new(), "x").await.unwrap();
    let h = headers(&[&format!("anybot_session={token}")]);
    assert!(current_device(&s, &h, None).await.unwrap().is_some());
    assert!(s.revoke_device(&id).await.unwrap());
    assert!(current_device(&s, &h, None).await.unwrap().is_none());
}

#[tokio::test]
async fn log_appends_an_auth_event_with_the_json_body() {
    let s = state("session-log");
    log(&s, "auth.logout", json!({"device_id": "d1"}))
        .await
        .unwrap();
    let events = s.db().read_since(0, 10).await.unwrap();
    let e = events
        .iter()
        .find(|e| e.data.kind == "auth.logout")
        .unwrap();
    assert_eq!(e.data.actor, "you");
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&e.data.body).unwrap(),
        json!({"device_id": "d1"})
    );
}
