//! Tests of the machine API: the pairing code and the hands' door.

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

// FR-mach-4
#[tokio::test]
async fn a_pair_code_is_six_digits_with_the_command_and_a_new_one_replaces_it() {
    let mut c = login("machines_code").await;
    let host = [("host", "10.0.0.25:7700")];
    let r = c
        .send(
            Method::POST,
            "/api/machines/pair-code",
            Some(json!({})),
            &host,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK);
    let code = r.json["code"].as_str().unwrap().to_owned();
    assert_eq!(code.len(), 6);
    assert!(code.chars().all(|ch| ch.is_ascii_digit()));
    assert_eq!(
        r.json["command"],
        json!(format!("anybot join 10.0.0.25 {code}"))
    );
    let ten_minutes = anybot_store::PAIR_TTL_MS;
    let left = r.json["expires_ms"].as_i64().unwrap() - anybot_store_now();
    assert!(left > ten_minutes - 5_000 && left <= ten_minutes);
    // a port that is not the default stays in the command
    let r2 = c
        .send(
            Method::POST,
            "/api/machines/pair-code",
            Some(json!({})),
            &[("host", "nas.local:7801")],
        )
        .await;
    let code2 = r2.json["code"].as_str().unwrap();
    assert_eq!(
        r2.json["command"],
        json!(format!("anybot join nas.local:7801 {code2}"))
    );
    if code != code2 {
        let old =
            c.db.take_pair_code(&code, anybot_store_now())
                .await
                .unwrap();
        assert_eq!(old, Err(anybot_store::PairError::Wrong));
    }
    assert_eq!(
        c.db.take_pair_code(code2, anybot_store_now())
            .await
            .unwrap(),
        Ok(())
    );
}

fn anybot_store_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(0))
}

#[tokio::test]
async fn pairing_needs_login_but_the_hands_door_does_not() {
    let mut c = Client::fresh("machines_auth");
    assert_eq!(
        c.send(
            Method::POST,
            "/api/machines/pair-code",
            Some(json!({})),
            &[]
        )
        .await
        .status,
        StatusCode::UNAUTHORIZED
    );
    // not a WebSocket request: the door answers itself, it does not ask for a login
    let r = c.get("/api/machine/ws").await;
    assert_ne!(r.status, StatusCode::UNAUTHORIZED);
}
