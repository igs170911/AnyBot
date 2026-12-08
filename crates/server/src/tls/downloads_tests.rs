//! Tests of the root certificate downloads: file formats, names, languages, not-ready answers.

use axum::http::{StatusCode, header};
use time::OffsetDateTime;

use super::*;
use crate::test_support::{Client, temp_db, vault_of};

async fn with_root(name: &str) -> Client {
    let db = temp_db(name);
    let names = ["mac", "127.0.0.1"].map(String::from).to_vec();
    super::super::certs::ensure(&db, &vault_of(&db), &names, OffsetDateTime::now_utc())
        .await
        .unwrap();
    Client::new(db)
}

fn header_of(r: &crate::test_support::Reply, name: header::HeaderName) -> String {
    r.headers[name].to_str().unwrap().to_owned()
}

#[test]
fn only_a_browser_that_asks_for_english_first_gets_english() {
    let with = |v: &str| {
        let mut h = HeaderMap::new();
        h.insert(header::ACCEPT_LANGUAGE, v.parse().unwrap());
        lang_of(&h)
    };
    assert_eq!(with("en-US,zh;q=0.8"), Lang::En);
    assert_eq!(with("EN"), Lang::En);
    assert_eq!(with("zh-TW,en;q=0.5"), Lang::ZhTw);
    assert_eq!(with("e"), Lang::ZhTw);
    assert_eq!(lang_of(&HeaderMap::new()), Lang::ZhTw);
}

#[test]
fn a_file_name_in_any_language_is_percent_encoded() {
    let d = disposition("根憑證.cer");
    assert!(
        d.starts_with("attachment; filename=\"AnyBot-root\";"),
        "{d}"
    );
    assert!(
        d.ends_with("filename*=UTF-8''%E6%A0%B9%E6%86%91%E8%AD%89.cer"),
        "{d}"
    );
    assert!(disposition("a b").ends_with("a%20b"));
    assert!(disposition("Plain-1.pem").ends_with("''Plain-1.pem"));
}

#[test]
fn profile_ids_look_like_version_4_uuids_and_follow_the_certificate() {
    let id = uuid_of(b"cert", "root");
    let parts: Vec<&str> = id.split('-').collect();
    let sizes: Vec<usize> = parts.iter().map(|p| p.len()).collect();
    assert_eq!(sizes, [8, 4, 4, 4, 12]);
    assert!(parts[2].starts_with('4') && parts[3].starts_with('A'));
    assert_eq!(id, uuid_of(b"cert", "root"));
    assert_ne!(id, uuid_of(b"cert", "profile"));
    assert_ne!(id, uuid_of(b"other", "root"));
}

#[test]
fn the_profile_wraps_the_certificate_body_and_uses_the_language() {
    let pem = format!(
        "-----BEGIN CERTIFICATE-----\n{}\n-----END CERTIFICATE-----\n",
        "QUJD".repeat(40)
    );
    let zh = profile(&pem, b"der", Lang::ZhTw);
    let en = profile(&pem, b"der", Lang::En);
    assert!(zh.starts_with("<?xml"));
    assert!(zh.contains("com.apple.security.root"));
    assert!(!zh.contains("-----BEGIN"));
    assert_ne!(zh, en);
    assert!(en.contains(text(Lang::En, "tls.profile_name")));
    let data: Vec<&str> = zh
        .lines()
        .filter(|l| l.trim_start().starts_with("QUJD"))
        .collect();
    assert_eq!(data.len(), 4, "160 characters wrap at 52");
    assert!(data.iter().all(|l| l.trim().len() <= 52));
}

#[tokio::test]
async fn before_https_was_ever_on_every_download_is_not_found_in_the_askers_language() {
    let mut c = Client::fresh("downloads-none");
    for path in [
        "/anybot-root.cer",
        "/anybot-root.pem",
        "/anybot-root.mobileconfig",
    ] {
        let zh = c.get(path).await;
        assert_eq!(zh.status, StatusCode::NOT_FOUND, "{path}");
        assert_eq!(zh.text, text(Lang::ZhTw, "tls.not_ready"));
        let en = c
            .send(
                axum::http::Method::GET,
                path,
                None,
                &[("accept-language", "en")],
            )
            .await;
        assert_eq!(en.text, text(Lang::En, "tls.not_ready"));
    }
}

#[tokio::test]
async fn the_pem_download_is_the_stored_root() {
    let mut c = with_root("downloads-pem").await;
    let r = c.get("/anybot-root.pem").await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(
        header_of(&r, header::CONTENT_TYPE),
        "application/x-pem-file"
    );
    assert_eq!(header_of(&r, header::CACHE_CONTROL), "no-store");
    assert!(header_of(&r, header::CONTENT_DISPOSITION).ends_with(".pem"));
    assert_eq!(
        r.text,
        super::super::certs::root_pem(&c.db).await.unwrap().unwrap()
    );
}

#[tokio::test]
async fn the_cer_download_is_the_der_of_the_root() {
    let mut c = with_root("downloads-cer").await;
    let r = c.get("/anybot-root.cer").await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(
        header_of(&r, header::CONTENT_TYPE),
        "application/x-x509-ca-cert"
    );
    let pem = super::super::certs::root_pem(&c.db).await.unwrap().unwrap();
    let der = super::super::certs::der_of_root(&pem).unwrap();
    // the reply keeps the body as lossy text: the same lossy text as the DER bytes
    assert_eq!(r.text, String::from_utf8_lossy(&der));
    assert!(header_of(&r, header::CONTENT_DISPOSITION).contains(".cer"));
}

#[tokio::test]
async fn the_mobileconfig_download_carries_the_root_for_ios() {
    let mut c = with_root("downloads-profile").await;
    let r = c.get("/anybot-root.mobileconfig").await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(
        header_of(&r, header::CONTENT_TYPE),
        "application/x-apple-aspen-config"
    );
    assert!(r.text.contains("<key>PayloadContent</key>"));
    // a Mac installs it for the whole computer
    assert!(
        r.text
            .contains("<key>PayloadScope</key>\n\t<string>System</string>")
    );
    let again = c.get("/anybot-root.mobileconfig").await;
    assert_eq!(r.text, again.text, "the same root makes the same profile");
}
