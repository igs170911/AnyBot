//! Keeping the certificates in the database: create, renew, read back, and turn into a TLS config.

use std::sync::Arc;

use anybot_store::{CertRole, CertRow, Db, Vault};
use rustls::ServerConfig;
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use time::OffsetDateTime;

use super::{TlsError, authority};

/// A site certificate is replaced this long before it runs out.
const RENEW_BEFORE_MS: i64 = 30 * 24 * 3600 * 1000;

fn now_ms(now: OffsetDateTime) -> i64 {
    i64::try_from(now.unix_timestamp_nanos() / 1_000_000).unwrap_or(i64::MAX)
}

async fn key_of(db: &Db, vault: &Vault, row: &CertRow) -> Result<String, TlsError> {
    vault
        .reveal_for_request(db, row.key_secret_id)
        .await?
        .ok_or(TlsError::Missing)
}

async fn store(
    db: &Db,
    vault: &Vault,
    role: CertRole,
    issued: authority::Issued,
    names: Vec<String>,
) -> Result<(), TlsError> {
    let id = vault
        .put(db, &format!("https-{role:?}-key"), &issued.key_pem)
        .await?;
    let row = CertRow {
        cert_pem: issued.cert_pem,
        key_secret_id: id,
        names_json: serde_json::to_string(&names).unwrap_or_else(|_| "[]".to_owned()),
        expires_ms: issued.expires_ms,
    };
    db.put_cert(role, row).await?;
    Ok(())
}

fn stored_names(row: &CertRow) -> Vec<String> {
    serde_json::from_str(&row.names_json).unwrap_or_default()
}

/// Make sure the root exists (created on first use) and that the site
/// certificate is signed by it, is not about to expire and covers every
/// name in `names`; otherwise issue a new one from the same root.
pub(crate) async fn ensure(
    db: &Db,
    vault: &Vault,
    names: &[String],
    now: OffsetDateTime,
) -> Result<(), TlsError> {
    let root = match db.get_cert(CertRole::Root).await? {
        Some(r) => r,
        None => {
            let host = names.first().map_or("anybot", String::as_str);
            let cn = authority::root_cn(host);
            let issued = authority::new_root(&cn, now)?;
            store(db, vault, CertRole::Root, issued, vec![cn]).await?;
            db.get_cert(CertRole::Root)
                .await?
                .ok_or(TlsError::Missing)?
        }
    };
    if let Some(site) = db.get_cert(CertRole::Site).await? {
        let have = stored_names(&site);
        let covered = names.iter().all(|n| have.contains(n));
        if covered && site.expires_ms - now_ms(now) > RENEW_BEFORE_MS {
            return Ok(());
        }
    }
    let cn = stored_names(&root).into_iter().next().unwrap_or_default();
    let root_key = key_of(db, vault, &root).await?;
    let issued = authority::new_site(&cn, &root_key, names, now)?;
    store(db, vault, CertRole::Site, issued, names.to_vec()).await
}

fn parse_chain(pem: &str) -> Result<Vec<CertificateDer<'static>>, TlsError> {
    let chain: Vec<_> = CertificateDer::pem_slice_iter(pem.as_bytes())
        .collect::<Result<_, _>>()
        .map_err(|e| TlsError::Pem {
            code: "cert_format",
            detail: e.to_string(),
        })?;
    if chain.is_empty() {
        return Err(TlsError::Pem {
            code: "cert_no_block",
            detail: String::new(),
        });
    }
    Ok(chain)
}

/// A TLS configuration that answers with `cert_pem` (a chain) and `key_pem`.
pub(crate) fn config_from_pem(
    cert_pem: &str,
    key_pem: &str,
) -> Result<Arc<ServerConfig>, TlsError> {
    let mut config = build_config(cert_pem, key_pem)?;
    // axum is built with HTTP/1 only here; offering h2 would make browsers speak what it cannot read.
    config.alpn_protocols = vec![b"http/1.1".to_vec()];
    Ok(Arc::new(config))
}

fn build_config(cert_pem: &str, key_pem: &str) -> Result<ServerConfig, TlsError> {
    let chain = parse_chain(cert_pem)?;
    let key = PrivateKeyDer::from_pem_slice(key_pem.as_bytes()).map_err(|e| TlsError::Pem {
        code: "key_format",
        detail: e.to_string(),
    })?;
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    Ok(ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()?
        .with_no_client_auth()
        .with_single_cert(chain, key)?)
}

/// The configuration for hands (FR-mach-5): always the site certificate the
/// root signed, never an uploaded one, whether https is on or not.
pub(crate) async fn machine_config(db: &Db, vault: &Vault) -> Result<Arc<ServerConfig>, TlsError> {
    let row = db
        .get_cert(CertRole::Site)
        .await?
        .ok_or(TlsError::Missing)?;
    let mut config = build_config(&row.cert_pem, &key_of(db, vault, &row).await?)?;
    config.alpn_protocols = vec![anybot_machine::pin::ALPN.to_vec()];
    Ok(Arc::new(config))
}

/// The configuration to serve with: the uploaded certificate if there is
/// one, else the site certificate.
pub(crate) async fn load_config(db: &Db, vault: &Vault) -> Result<Arc<ServerConfig>, TlsError> {
    let row = match db.get_cert(CertRole::Custom).await? {
        Some(r) => r,
        None => db
            .get_cert(CertRole::Site)
            .await?
            .ok_or(TlsError::Missing)?,
    };
    config_from_pem(&row.cert_pem, &key_of(db, vault, &row).await?)
}

/// Check an uploaded certificate and key, and say when the certificate expires.
pub(crate) fn validate_custom(cert_pem: &str, key_pem: &str) -> Result<i64, TlsError> {
    config_from_pem(cert_pem, key_pem)?;
    let chain = parse_chain(cert_pem)?;
    let leaf = chain.first().ok_or(TlsError::Missing)?;
    let (_, parsed) =
        x509_parser::parse_x509_certificate(leaf.as_ref()).map_err(|e| TlsError::Pem {
            code: "cert_unreadable",
            detail: e.to_string(),
        })?;
    Ok(parsed.validity().not_after.timestamp().saturating_mul(1000))
}

/// The root certificate as PEM, if it was made.
pub(crate) async fn root_pem(db: &Db) -> Result<Option<String>, TlsError> {
    Ok(db.get_cert(CertRole::Root).await?.map(|r| r.cert_pem))
}

/// When the uploaded certificate expires.
pub(crate) async fn custom_expiry_ms(db: &Db) -> Result<Option<i64>, TlsError> {
    Ok(db.get_cert(CertRole::Custom).await?.map(|r| r.expires_ms))
}

/// When the site certificate expires.
pub(crate) async fn site_expiry_ms(db: &Db) -> Result<Option<i64>, TlsError> {
    Ok(db.get_cert(CertRole::Site).await?.map(|r| r.expires_ms))
}

/// The root certificate as DER bytes.
pub(crate) fn der_of_root(pem: &str) -> Result<Vec<u8>, TlsError> {
    let chain = parse_chain(pem)?;
    Ok(chain
        .first()
        .map(|c| c.as_ref().to_vec())
        .unwrap_or_default())
}

/// SHA-256 of the DER of `pem`'s first certificate, as `4F:9A:...`.
pub(crate) fn fingerprint(pem: &str) -> Result<String, TlsError> {
    use sha2::{Digest, Sha256};
    let der = der_of_root(pem)?;
    let hex: Vec<String> = Sha256::digest(&der)
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect();
    Ok(hex.join(":"))
}

#[cfg(test)]
#[path = "certs_tests.rs"]
mod tests;
