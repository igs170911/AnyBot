//! The hand's side of TLS: it trusts the host's own authority and nobody else (FR-mach-5, NFR-mach-5).
//!
//! Pairing meets the host once without knowing it ([`Recording`] keeps what
//! the host showed); after that the hand only trusts the authority it was
//! given then ([`pinned`]), whatever name the host's address has now.

use std::sync::{Arc, Mutex};

use rustls::client::WebPkiServerVerifier;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{CryptoProvider, WebPkiSupportedAlgorithms, aws_lc_rs};
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{
    CertificateError, ClientConfig, DigitallySignedStruct, Error, RootCertStore, SignatureScheme,
};
use sha2::{Digest, Sha256};

/// What a hand offers in the TLS handshake, so the host answers with the certificate made for hands.
pub const ALPN: &[u8] = b"anybot-machine";

fn provider() -> Arc<CryptoProvider> {
    Arc::new(aws_lc_rs::default_provider())
}

/// The certificates in `pem`.
pub fn certs_of(pem: &str) -> Vec<CertificateDer<'static>> {
    CertificateDer::pem_slice_iter(pem.as_bytes())
        .filter_map(Result::ok)
        .collect()
}

/// SHA-256 of the first certificate in `pem`, as `4F:9A:...` (what the host's page shows too).
pub fn fingerprint(pem: &str) -> String {
    let der = certs_of(pem)
        .into_iter()
        .next()
        .unwrap_or_else(|| CertificateDer::from(Vec::new()));
    Sha256::digest(der.as_ref())
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<_>>()
        .join(":")
}

/// Accepts the host the first time and keeps the certificates it showed.
#[derive(Debug)]
pub struct Recording {
    algs: WebPkiSupportedAlgorithms,
    seen: Mutex<Vec<CertificateDer<'static>>>,
}

impl Recording {
    /// A verifier that has seen nothing yet.
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            algs: provider().signature_verification_algorithms,
            seen: Mutex::new(Vec::new()),
        })
    }

    /// What the host showed: the certificate and those that came with it.
    pub fn seen(&self) -> Vec<CertificateDer<'static>> {
        self.seen
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    /// A TLS client configuration that uses this verifier.
    pub fn config(self: &Arc<Self>) -> Arc<ClientConfig> {
        let mut c = ClientConfig::builder_with_provider(provider())
            .with_safe_default_protocol_versions()
            .map_or_else(
                |_| {
                    ClientConfig::builder()
                        .dangerous()
                        .with_custom_certificate_verifier(self.clone())
                        .with_no_client_auth()
                },
                |b| {
                    b.dangerous()
                        .with_custom_certificate_verifier(self.clone())
                        .with_no_client_auth()
                },
            );
        c.alpn_protocols = vec![ALPN.to_vec()];
        Arc::new(c)
    }
}

impl ServerCertVerifier for Recording {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, Error> {
        let mut seen = self
            .seen
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        seen.clear();
        seen.push(end_entity.clone().into_owned());
        seen.extend(intermediates.iter().map(|c| c.clone().into_owned()));
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        m: &[u8],
        c: &CertificateDer<'_>,
        d: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        rustls::crypto::verify_tls12_signature(m, c, d, &self.algs)
    }

    fn verify_tls13_signature(
        &self,
        m: &[u8],
        c: &CertificateDer<'_>,
        d: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        rustls::crypto::verify_tls13_signature(m, c, d, &self.algs)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.algs.supported_schemes()
    }
}

/// Trusts what the authority `root_pem` signed, for any name.
#[derive(Debug)]
struct Pinned {
    inner: Arc<WebPkiServerVerifier>,
}

impl ServerCertVerifier for Pinned {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        server_name: &ServerName<'_>,
        ocsp: &[u8],
        now: UnixTime,
    ) -> Result<ServerCertVerified, Error> {
        match self
            .inner
            .verify_server_cert(end_entity, intermediates, server_name, ocsp, now)
        {
            // the address of the host may change; who signed it is what counts
            Err(Error::InvalidCertificate(
                CertificateError::NotValidForName | CertificateError::NotValidForNameContext { .. },
            )) => Ok(ServerCertVerified::assertion()),
            other => other,
        }
    }

    fn verify_tls12_signature(
        &self,
        m: &[u8],
        c: &CertificateDer<'_>,
        d: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        self.inner.verify_tls12_signature(m, c, d)
    }

    fn verify_tls13_signature(
        &self,
        m: &[u8],
        c: &CertificateDer<'_>,
        d: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        self.inner.verify_tls13_signature(m, c, d)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.inner.supported_verify_schemes()
    }
}

fn verifier_for(root_pem: &str) -> Result<Arc<WebPkiServerVerifier>, String> {
    let mut roots = RootCertStore::empty();
    let (added, _) = roots.add_parsable_certificates(certs_of(root_pem));
    if added == 0 {
        return Err("no certificate in the pinned authority".to_owned());
    }
    WebPkiServerVerifier::builder_with_provider(Arc::new(roots), provider())
        .build()
        .map_err(|e| e.to_string())
}

/// A TLS client configuration that trusts only the authority `root_pem`.
pub fn pinned(root_pem: &str) -> Result<Arc<ClientConfig>, String> {
    let inner = verifier_for(root_pem)?;
    let mut c = ClientConfig::builder_with_provider(provider())
        .with_safe_default_protocol_versions()
        .map_err(|e| e.to_string())?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(Pinned { inner }))
        .with_no_client_auth();
    c.alpn_protocols = vec![ALPN.to_vec()];
    Ok(Arc::new(c))
}

/// Whether the certificates the host showed (`seen`, leaf first) are signed by `root_pem`.
pub fn signed_by(seen: &[CertificateDer<'static>], root_pem: &str) -> bool {
    let (Some(leaf), Ok(v)) = (seen.first(), verifier_for(root_pem)) else {
        return false;
    };
    let name = ServerName::try_from("anybot").ok();
    let Some(name) = name else { return false };
    let r = Pinned { inner: v }.verify_server_cert(leaf, &seen[1..], &name, &[], UnixTime::now());
    r.is_ok()
}
