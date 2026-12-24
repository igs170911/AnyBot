//! Tests of making, renewing and using the certificates.

use std::sync::Arc;

use anybot_store::{CertRole, Db};
use rustls::pki_types::ServerName;
use rustls::pki_types::pem::PemObject;
use rustls::{ClientConfig, ClientConnection, RootCertStore, ServerConnection};
use time::{Duration, OffsetDateTime};

use super::certs::{self, config_from_pem};
use crate::test_support::{temp_db, vault_of};

fn names(extra: &[&str]) -> Vec<String> {
    let mut n: Vec<String> = ["mac", "mac.local", "localhost", "127.0.0.1", "::1"]
        .iter()
        .map(ToString::to_string)
        .collect();
    n.extend(extra.iter().map(ToString::to_string));
    n
}

pub(super) fn client_trusting(root_pem: &str) -> Arc<ClientConfig> {
    let mut store = RootCertStore::empty();
    for c in rustls::pki_types::CertificateDer::pem_slice_iter(root_pem.as_bytes()) {
        store.add(c.unwrap()).unwrap();
    }
    client_with(store)
}

pub(super) fn client_with(store: RootCertStore) -> Arc<ClientConfig> {
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    Arc::new(
        ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_root_certificates(store)
            .with_no_client_auth(),
    )
}

/// Run a TLS handshake in memory; Ok if it completes.
fn handshake(
    client: Arc<ClientConfig>,
    server: Arc<rustls::ServerConfig>,
    name: &str,
) -> Result<(), rustls::Error> {
    let mut c = ClientConnection::new(client, ServerName::try_from(name.to_owned()).unwrap())?;
    let mut s = ServerConnection::new(server)?;
    for _ in 0..20 {
        let mut buf = Vec::new();
        c.write_tls(&mut buf).unwrap();
        s.read_tls(&mut buf.as_slice()).unwrap();
        s.process_new_packets()?;
        let mut buf = Vec::new();
        s.write_tls(&mut buf).unwrap();
        c.read_tls(&mut buf.as_slice()).unwrap();
        c.process_new_packets()?;
        if !c.is_handshaking() && !s.is_handshaking() {
            return Ok(());
        }
    }
    Err(rustls::Error::General(
        "handshake did not finish".to_owned(),
    ))
}

async fn trust(db: &Db) -> (String, Arc<rustls::ServerConfig>) {
    let root = certs::root_pem(db).await.unwrap().unwrap();
    let cfg = certs::load_config(db, &vault_of(db)).await.unwrap();
    (root, cfg)
}

#[tokio::test]
async fn site_cert_verifies_against_root_for_every_name() {
    let db = temp_db("tls-verify");
    let vault = vault_of(&db);
    let n = names(&["10.0.0.25"]);
    certs::ensure(&db, &vault, &n, OffsetDateTime::now_utc())
        .await
        .unwrap();
    let (root, server) = trust(&db).await;
    for name in [
        "mac",
        "mac.local",
        "localhost",
        "127.0.0.1",
        "::1",
        "10.0.0.25",
    ] {
        handshake(client_trusting(&root), server.clone(), name).unwrap();
    }
    assert!(handshake(client_trusting(&root), server, "example.com").is_err());
}

#[tokio::test]
async fn other_root_is_not_trusted() {
    let a = temp_db("tls-other-a");
    let b = temp_db("tls-other-b");
    for db in [&a, &b] {
        certs::ensure(db, &vault_of(db), &names(&[]), OffsetDateTime::now_utc())
            .await
            .unwrap();
    }
    let (root_b, _) = trust(&b).await;
    let (_, server_a) = trust(&a).await;
    assert!(handshake(client_trusting(&root_b), server_a, "mac").is_err());
}

#[tokio::test]
async fn new_ip_reissues_from_same_root_and_keys_are_not_plain() {
    let db = temp_db("tls-reissue");
    let vault = vault_of(&db);
    let now = OffsetDateTime::now_utc();
    certs::ensure(&db, &vault, &names(&[]), now).await.unwrap();
    let (root_before, _) = trust(&db).await;
    let site_before = db.get_cert(CertRole::Site).await.unwrap().unwrap();
    // nothing changed: nothing is reissued
    certs::ensure(&db, &vault, &names(&[]), now).await.unwrap();
    let same = db.get_cert(CertRole::Site).await.unwrap().unwrap();
    assert_eq!(same.cert_pem, site_before.cert_pem);
    // a new address appears
    certs::ensure(&db, &vault, &names(&["192.168.7.9"]), now)
        .await
        .unwrap();
    let (root_after, server) = trust(&db).await;
    assert_eq!(root_before, root_after);
    handshake(client_trusting(&root_before), server, "192.168.7.9").unwrap();
    let site = db.get_cert(CertRole::Site).await.unwrap().unwrap();
    assert_ne!(site.cert_pem, site_before.cert_pem);
    // the private keys are sealed, not stored as PEM
    let dir = db.path().parent().unwrap().to_owned();
    for f in std::fs::read_dir(dir).unwrap() {
        let raw = std::fs::read(f.unwrap().path()).unwrap();
        assert!(!String::from_utf8_lossy(&raw).contains("PRIVATE KEY"));
    }
}

#[tokio::test]
async fn near_expiry_reissues() {
    let db = temp_db("tls-expiry");
    let vault = vault_of(&db);
    let now = OffsetDateTime::now_utc();
    certs::ensure(&db, &vault, &names(&[]), now).await.unwrap();
    let before = db.get_cert(CertRole::Site).await.unwrap().unwrap();
    // 340 days later the certificate has under 30 days left
    let later = now + Duration::days(340);
    certs::ensure(&db, &vault, &names(&[]), later)
        .await
        .unwrap();
    let after = db.get_cert(CertRole::Site).await.unwrap().unwrap();
    assert_ne!(before.cert_pem, after.cert_pem);
    assert!(after.expires_ms > before.expires_ms);
    assert_eq!(db.get_cert(CertRole::Root).await.unwrap().iter().count(), 1);
}

#[tokio::test]
async fn custom_cert_takes_priority_and_bad_input_is_refused() {
    let other = temp_db("tls-custom-src");
    let ov = vault_of(&other);
    certs::ensure(&other, &ov, &names(&[]), OffsetDateTime::now_utc())
        .await
        .unwrap();
    let site = other.get_cert(CertRole::Site).await.unwrap().unwrap();
    let key = ov
        .reveal_for_request(&other, site.key_secret_id)
        .await
        .unwrap()
        .unwrap();
    assert!(certs::validate_custom(&site.cert_pem, &key).unwrap() > 0);
    assert!(certs::validate_custom("nope", &key).is_err());
    assert!(certs::validate_custom(&site.cert_pem, "nope").is_err());
    // a key that does not belong to the certificate
    let (wrong, _) = (
        {
            let r = certs::root_pem(&other).await.unwrap();
            r.unwrap()
        },
        0,
    );
    assert!(config_from_pem(&wrong, &key).is_err());
}

// every kind of certificate failure reaches the API as a code the page translates, with its detail as a parameter
#[test]
fn certificate_errors_become_a_code_and_a_detail() {
    use super::TlsError;
    assert_eq!(TlsError::Missing.parts(), ("tls_missing", String::new()));
    let pem = TlsError::Pem {
        code: "tls_pem_bad",
        detail: "no block".into(),
    };
    assert_eq!(pem.parts(), ("tls_pem_bad", "no block".to_owned()));
    let store = TlsError::Store(anybot_store::Error::TooNew { found: 9, known: 1 });
    assert_eq!(store.parts().0, "internal");
    let config = TlsError::Config(rustls::Error::NoCertificatesPresented);
    assert_eq!(config.parts().0, "tls_config");
    assert!(!config.to_string().is_empty());
}

// After a restart the saved key cannot be opened: https stays off and says so, so the page is still reachable over http
#[tokio::test]
async fn https_whose_key_cannot_be_opened_stays_off_and_says_so() {
    let db = temp_db("tls-lost-key");
    let vault = vault_of(&db);
    let tls = super::Tls::with_names(names(&["anybot.test"]));
    let on = serde_json::json!(true);
    db.set_setting("server.https", anybot_store::Target::System, on, "user")
        .await
        .unwrap();
    tls.refresh(&db, &vault).await.unwrap();
    assert!(tls.enabled());
    std::fs::write(db.data_dir().join("master.key"), "ab".repeat(32)).unwrap();
    let tls = super::Tls::with_names(names(&["anybot.test"]));
    assert!(tls.refresh(&db, &vault_of(&db)).await.is_err());
    assert!(!tls.enabled());
    assert!(format!("{tls:?}").contains("enabled: false"));
}
