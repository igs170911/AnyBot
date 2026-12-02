//! Tests of the root authority and the site certificate as X.509 documents.

use time::{Duration, OffsetDateTime};
use x509_parser::pem::parse_x509_pem;

use super::*;

fn parsed<R>(pem: &str, f: impl FnOnce(&x509_parser::certificate::X509Certificate<'_>) -> R) -> R {
    let (_, block) = parse_x509_pem(pem.as_bytes()).unwrap();
    let cert = block.parse_x509().unwrap();
    f(&cert)
}

fn now() -> OffsetDateTime {
    OffsetDateTime::now_utc()
}

#[test]
fn the_root_is_named_after_the_machine() {
    assert_eq!(root_cn("mac"), "AnyBot Root CA mac");
}

#[test]
fn a_root_is_a_ca_valid_for_ten_years() {
    let t = now();
    let root = new_root(&root_cn("mac"), t).unwrap();
    parsed(&root.cert_pem, |c| {
        assert!(c.is_ca());
        assert!(c.subject().to_string().contains("AnyBot Root CA mac"));
        assert_eq!(c.subject(), c.issuer());
    });
    let ten_years = (t + Duration::days(3650)).unix_timestamp() * 1000;
    assert_eq!(root.expires_ms / 1000, ten_years / 1000);
    assert!(root.key_pem.contains("PRIVATE KEY"));
}

#[test]
fn two_roots_never_share_a_key() {
    let a = new_root("x", now()).unwrap();
    let b = new_root("x", now()).unwrap();
    assert_ne!(a.key_pem, b.key_pem);
    assert_ne!(a.cert_pem, b.cert_pem);
}

#[test]
fn a_site_certificate_lists_every_name_and_is_issued_by_the_root() {
    let t = now();
    let root = new_root("AnyBot Root CA mac", t).unwrap();
    let names = ["mac.local", "127.0.0.1", "::1"].map(String::from);
    let site = new_site("AnyBot Root CA mac", &root.key_pem, &names, t).unwrap();
    parsed(&site.cert_pem, |c| {
        assert!(!c.is_ca());
        assert!(c.issuer().to_string().contains("AnyBot Root CA mac"));
        let san = c.subject_alternative_name().unwrap().unwrap();
        assert_eq!(san.value.general_names.len(), 3);
        let text = format!("{:?}", san.value.general_names);
        assert!(text.contains("mac.local"), "{text}");
    });
    let year = (t + Duration::days(SITE_DAYS)).unix_timestamp();
    assert_eq!(site.expires_ms / 1000, year);
}

#[test]
fn the_site_certificate_is_named_after_its_first_name() {
    let root = new_root("R", now()).unwrap();
    let site = new_site("R", &root.key_pem, &["box.local".to_owned()], now()).unwrap();
    parsed(&site.cert_pem, |c| {
        assert!(c.subject().to_string().contains("box.local"));
    });
}

#[test]
fn a_name_that_is_not_plain_ascii_is_refused() {
    let root = new_root("R", now()).unwrap();
    let bad = ["名稱.local".to_owned()];
    let err = new_site("R", &root.key_pem, &bad, now()).unwrap_err();
    assert!(matches!(err, TlsError::Make(_)), "{err:?}");
}

#[test]
fn a_root_key_that_is_not_a_key_is_refused() {
    let err = new_site("R", "garbage", &["a.local".to_owned()], now()).unwrap_err();
    assert!(matches!(err, TlsError::Make(_)), "{err:?}");
}
