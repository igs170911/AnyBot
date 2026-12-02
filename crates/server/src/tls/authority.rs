//! Making certificates: AnyBot's own root authority and the site certificate it signs.

use std::net::IpAddr;

use rcgen::{
    BasicConstraints, CertificateParams, DistinguishedName, DnType, ExtendedKeyUsagePurpose, IsCa,
    Issuer, KeyPair, KeyUsagePurpose, SanType,
};
use time::{Duration, OffsetDateTime};

use super::TlsError;

/// How long the root authority is valid.
const ROOT_DAYS: i64 = 3650;
/// How long a site certificate is valid (Apple refuses more than 398 days).
pub(crate) const SITE_DAYS: i64 = 365;

/// A new certificate with its private key, both as PEM.
#[derive(Debug)]
pub(crate) struct Issued {
    pub cert_pem: String,
    pub key_pem: String,
    pub expires_ms: i64,
}

/// The common name of the root for a machine called `host`.
pub(crate) fn root_cn(host: &str) -> String {
    format!("AnyBot Root CA {host}")
}

fn name_of(cn: &str) -> DistinguishedName {
    let mut dn = DistinguishedName::new();
    dn.push(DnType::OrganizationName, "AnyBot");
    dn.push(DnType::CommonName, cn);
    dn
}

fn root_params(cn: &str) -> CertificateParams {
    let mut p = CertificateParams::default();
    p.distinguished_name = name_of(cn);
    p.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    p.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];
    p
}

fn millis(t: OffsetDateTime) -> i64 {
    i64::try_from(t.unix_timestamp_nanos() / 1_000_000).unwrap_or(i64::MAX)
}

/// A new root authority called `cn`, valid for ten years from `now`.
pub(crate) fn new_root(cn: &str, now: OffsetDateTime) -> Result<Issued, TlsError> {
    let mut params = root_params(cn);
    params.not_before = now - Duration::days(1);
    params.not_after = now + Duration::days(ROOT_DAYS);
    let key = KeyPair::generate()?;
    let cert = params.self_signed(&key)?;
    Ok(Issued {
        cert_pem: cert.pem(),
        key_pem: key.serialize_pem(),
        expires_ms: millis(params.not_after),
    })
}

fn san_of(name: &str) -> Result<SanType, TlsError> {
    match name.parse::<IpAddr>() {
        Ok(ip) => Ok(SanType::IpAddress(ip)),
        Err(_) => Ok(SanType::DnsName(name.try_into()?)),
    }
}

/// A site certificate for `names` (host names and IP addresses), signed by the
/// root called `root_cn` whose private key is `root_key_pem`.
pub(crate) fn new_site(
    root_cn: &str,
    root_key_pem: &str,
    names: &[String],
    now: OffsetDateTime,
) -> Result<Issued, TlsError> {
    let issuer = Issuer::new(root_params(root_cn), KeyPair::from_pem(root_key_pem)?);
    let mut params = CertificateParams::default();
    params.distinguished_name = name_of(names.first().map_or("AnyBot", String::as_str));
    params.subject_alt_names = names
        .iter()
        .map(|n| san_of(n))
        .collect::<Result<Vec<_>, _>>()?;
    params.key_usages = vec![
        KeyUsagePurpose::DigitalSignature,
        KeyUsagePurpose::KeyEncipherment,
    ];
    params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
    params.not_before = now - Duration::days(1);
    params.not_after = now + Duration::days(SITE_DAYS);
    let key = KeyPair::generate()?;
    let cert = params.signed_by(&key, &issuer)?;
    Ok(Issued {
        cert_pem: cert.pem(),
        key_pem: key.serialize_pem(),
        expires_ms: millis(params.not_after),
    })
}

#[cfg(test)]
#[path = "authority_tests.rs"]
mod tests;
