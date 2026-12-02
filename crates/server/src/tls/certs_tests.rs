//! Tests of storing, renewing, validating and fingerprinting certificates.

use anybot_store::{CertRole, CertRow};
use time::{Duration, OffsetDateTime};

use super::*;
use crate::test_support::{temp_db, vault_of};

fn host_names() -> Vec<String> {
    ["mac", "localhost", "127.0.0.1"].map(String::from).to_vec()
}

async fn made(name: &str) -> (Db, Vault) {
    let db = temp_db(name);
    let vault = vault_of(&db);
    ensure(&db, &vault, &host_names(), OffsetDateTime::now_utc())
        .await
        .unwrap();
    (db, vault)
}

fn pem_error_code(e: &TlsError) -> &'static str {
    match e {
        TlsError::Pem { code, .. } => code,
        other => panic!("not a PEM error: {other:?}"),
    }
}

#[tokio::test]
async fn the_root_is_named_after_the_first_name_and_kept_across_reissues() {
    let (db, vault) = made("certs-root-name").await;
    let root = db.get_cert(CertRole::Root).await.unwrap().unwrap();
    assert_eq!(stored_names(&root), ["AnyBot Root CA mac"]);
    let more = [host_names(), vec!["10.1.1.1".to_owned()]].concat();
    ensure(&db, &vault, &more, OffsetDateTime::now_utc())
        .await
        .unwrap();
    let again = db.get_cert(CertRole::Root).await.unwrap().unwrap();
    assert_eq!(again.cert_pem, root.cert_pem);
    let site = db.get_cert(CertRole::Site).await.unwrap().unwrap();
    assert_eq!(stored_names(&site), more);
}

#[tokio::test]
async fn a_certificate_close_to_expiry_is_replaced_but_a_fresh_one_is_not() {
    let (db, vault) = made("certs-renew").await;
    let before = db.get_cert(CertRole::Site).await.unwrap().unwrap();
    let soon = OffsetDateTime::now_utc() + Duration::days(340);
    ensure(&db, &vault, &host_names(), soon).await.unwrap();
    let renewed = db.get_cert(CertRole::Site).await.unwrap().unwrap();
    assert_ne!(renewed.cert_pem, before.cert_pem);
    assert!(renewed.expires_ms > before.expires_ms);
    let later = OffsetDateTime::now_utc() + Duration::days(100);
    ensure(&db, &vault, &host_names(), later).await.unwrap();
    let kept = db.get_cert(CertRole::Site).await.unwrap().unwrap();
    assert_eq!(kept.cert_pem, renewed.cert_pem);
}

#[tokio::test]
async fn the_expiry_readers_report_each_role_or_nothing() {
    let db = temp_db("certs-expiry");
    assert_eq!(site_expiry_ms(&db).await.unwrap(), None);
    assert_eq!(custom_expiry_ms(&db).await.unwrap(), None);
    assert_eq!(root_pem(&db).await.unwrap(), None);
    let (db, _) = made("certs-expiry-made").await;
    let site = db.get_cert(CertRole::Site).await.unwrap().unwrap();
    assert_eq!(site_expiry_ms(&db).await.unwrap(), Some(site.expires_ms));
    assert_eq!(custom_expiry_ms(&db).await.unwrap(), None);
    assert!(
        root_pem(&db)
            .await
            .unwrap()
            .unwrap()
            .contains("BEGIN CERTIFICATE")
    );
}

#[tokio::test]
async fn nothing_to_serve_before_a_certificate_exists() {
    let db = temp_db("certs-none");
    let err = load_config(&db, &vault_of(&db)).await.unwrap_err();
    assert!(matches!(err, TlsError::Missing), "{err:?}");
}

#[tokio::test]
async fn the_served_configuration_speaks_http_1_only() {
    let (db, vault) = made("certs-alpn").await;
    let config = load_config(&db, &vault).await.unwrap();
    assert_eq!(config.alpn_protocols, [b"http/1.1".to_vec()]);
}

#[tokio::test]
async fn an_uploaded_certificate_is_served_instead_of_the_site_one() {
    let (db, vault) = made("certs-custom").await;
    let (cert, key) = super::super::own_pair_for_tests();
    let expires = validate_custom(&cert, &key).unwrap();
    let id = vault.put(&db, "https-Custom-key", &key).await.unwrap();
    let row = CertRow {
        cert_pem: cert.clone(),
        key_secret_id: id,
        names_json: "[]".to_owned(),
        expires_ms: expires,
    };
    db.put_cert(CertRole::Custom, row).await.unwrap();
    assert_eq!(custom_expiry_ms(&db).await.unwrap(), Some(expires));
    load_config(&db, &vault).await.unwrap();
    // proof that the upload is the one used: a broken upload fails, the good site one is not tried
    let (_, other_key) = super::super::own_pair_for_tests();
    let id = vault
        .put(&db, "https-Custom-key", &other_key)
        .await
        .unwrap();
    let row = CertRow {
        cert_pem: cert,
        key_secret_id: id,
        names_json: "[]".to_owned(),
        expires_ms: expires,
    };
    db.put_cert(CertRole::Custom, row).await.unwrap();
    let err = load_config(&db, &vault).await.unwrap_err();
    assert!(matches!(err, TlsError::Config(_)), "{err:?}");
}

#[test]
fn text_that_is_not_pem_is_refused_with_its_catalog_code() {
    let (cert, key) = super::super::own_pair_for_tests();
    assert_eq!(
        pem_error_code(&config_from_pem("nothing here", &key).unwrap_err()),
        "cert_no_block"
    );
    assert_eq!(
        pem_error_code(&config_from_pem(&cert, "nothing here").unwrap_err()),
        "key_format"
    );
    let broken = "-----BEGIN CERTIFICATE-----\n!!!\n-----END CERTIFICATE-----\n";
    assert_eq!(
        pem_error_code(&config_from_pem(broken, &key).unwrap_err()),
        "cert_format"
    );
}

#[test]
fn a_key_that_does_not_belong_to_the_certificate_is_refused() {
    let (cert, _) = super::super::own_pair_for_tests();
    let (_, other_key) = super::super::own_pair_for_tests();
    let err = validate_custom(&cert, &other_key).unwrap_err();
    assert!(matches!(err, TlsError::Config(_)), "{err:?}");
}

#[test]
fn a_valid_upload_reports_the_certificates_expiry() {
    let (cert, key) = super::super::own_pair_for_tests();
    let ms = validate_custom(&cert, &key).unwrap();
    let year = (OffsetDateTime::now_utc() + Duration::days(364)).unix_timestamp() * 1000;
    assert!(ms > year && ms < year + 3 * 86_400_000, "{ms}");
}

#[test]
fn the_fingerprint_is_32_upper_case_hex_pairs_and_follows_the_certificate() {
    let (a, _) = super::super::own_pair_for_tests();
    let (b, _) = super::super::own_pair_for_tests();
    let fp = fingerprint(&a).unwrap();
    let parts: Vec<&str> = fp.split(':').collect();
    assert_eq!(parts.len(), 32);
    assert!(parts.iter().all(|p| {
        p.len() == 2
            && p.chars()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_lowercase())
    }));
    assert_eq!(fp, fingerprint(&a).unwrap());
    assert_ne!(fp, fingerprint(&b).unwrap());
    assert!(fingerprint("junk").is_err());
}

#[test]
fn the_der_of_a_chain_is_its_first_certificate() {
    let (a, _) = super::super::own_pair_for_tests();
    let (b, _) = super::super::own_pair_for_tests();
    let chain = format!("{a}{b}");
    assert_eq!(der_of_root(&chain).unwrap(), der_of_root(&a).unwrap());
    assert_eq!(der_of_root(&a).unwrap()[0], 0x30);
}
