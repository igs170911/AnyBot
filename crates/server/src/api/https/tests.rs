//! Tests of the https API and the public root downloads.

use axum::http::{Method, StatusCode};
use serde_json::json;

use crate::test_support::{Client, temp_db, vault_of};
use crate::{AppState, tls};

async fn login(name: &str) -> Client {
    let db = temp_db(name);
    let names = [
        "mac",
        "mac.local",
        "localhost",
        "127.0.0.1",
        "::1",
        "10.0.0.25",
    ]
    .map(ToString::to_string)
    .to_vec();
    let state = AppState::new(db.clone(), vault_of(&db)).with_tls_names(names);
    let mut c = Client::with_state(db, state);
    let r = c
        .post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    c
}

const HOST: &[(&str, &str)] = &[("host", "10.0.0.25:7700")];

async fn put_enabled(c: &mut Client, on: bool) -> crate::test_support::Reply {
    c.send(
        Method::PUT,
        "/api/system/https",
        Some(json!({ "enabled": on })),
        HOST,
    )
    .await
}

#[tokio::test]
async fn https_api_needs_login_but_root_downloads_do_not() {
    let mut c = Client::fresh("https_auth");
    assert_eq!(
        c.get("/api/system/https").await.status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        c.send(
            Method::PUT,
            "/api/system/https",
            Some(json!({"enabled": true})),
            &[]
        )
        .await
        .status,
        StatusCode::UNAUTHORIZED
    );
    // no root yet: the download says so instead of serving the web page
    assert_eq!(
        c.get("/anybot-root.cer").await.status,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
// FR-mach-2
async fn enable_shows_addresses_fingerprint_and_public_downloads() {
    let mut c = login("https_enable").await;
    let r = c.send(Method::GET, "/api/system/https", None, HOST).await;
    assert_eq!(r.json["enabled"], false);
    assert!(r.json["root_fingerprint_sha256"].is_null());
    let r = put_enabled(&mut c, true).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    assert_eq!(r.json["enabled"], true);
    assert_eq!(r.json["custom"], false);
    let print = r.json["root_fingerprint_sha256"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(print.len(), 32 * 3 - 1);
    assert_eq!(
        r.json["addresses"],
        json!(["https://10.0.0.25:7700", "https://mac.local:7700"])
    );
    assert!(r.json["site_expires_ms"].as_i64().unwrap() > 0);
    // downloads need no login
    let mut anon = c.another();
    let cer = anon.get("/anybot-root.cer").await;
    assert_eq!(cer.status, StatusCode::OK);
    assert_eq!(cer.headers["content-type"], "application/x-x509-ca-cert");
    let pem = anon.get("/anybot-root.pem").await;
    assert!(pem.text.starts_with("-----BEGIN CERTIFICATE-----"));
    assert_eq!(tls::fingerprint(&pem.text).unwrap(), print);
    let profile = anon.get("/anybot-root.mobileconfig").await;
    assert_eq!(
        profile.headers["content-type"],
        "application/x-apple-aspen-config"
    );
    assert!(profile.text.contains("com.apple.security.root"));
    assert!(profile.text.contains("<data>"));
    // turning it off keeps the root and the fingerprint
    let r = put_enabled(&mut c, false).await;
    assert_eq!(r.json["enabled"], false);
    assert_eq!(r.json["root_fingerprint_sha256"], print);
}

// FR-set-19
#[tokio::test]
async fn custom_certificate_upload_and_removal() {
    let mut c = login("https_custom").await;
    let (cert, key) = crate::tls::own_pair_for_tests();
    let r = c
        .send(
            Method::POST,
            "/api/system/https/custom",
            Some(json!({"cert_pem": cert, "key_pem": key})),
            HOST,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    assert_eq!(r.json["custom"], true);
    let bad = c
        .send(
            Method::POST,
            "/api/system/https/custom",
            Some(json!({"cert_pem": "nope", "key_pem": key})),
            HOST,
        )
        .await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST);
    let r = c
        .send(Method::DELETE, "/api/system/https/custom", None, HOST)
        .await;
    assert_eq!(r.json["custom"], false);
}

#[tokio::test]
async fn qr_is_an_svg_of_the_http_download_link() {
    let mut c = login("https_qr").await;
    let r = c
        .send(Method::GET, "/api/system/https/qr?kind=cer", None, HOST)
        .await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.headers["content-type"], "image/svg+xml");
    assert!(r.text.contains("<svg"));
    let r = c
        .send(Method::GET, "/api/system/https/qr?kind=x", None, HOST)
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
}
