//! https: AnyBot's own certificate authority, the certificates, and one port for both protocols.

mod authority;
mod certs;
mod downloads;
mod mux;
mod names;
mod redirect;

#[cfg(test)]
mod serve_tests;
#[cfg(test)]
mod tests;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};

use rustls::ServerConfig;

pub(crate) use certs::{
    custom_expiry_ms, fingerprint, load_config, root_pem, site_expiry_ms, validate_custom,
};
pub(crate) use downloads::{lang_of, routes as download_routes};
pub(crate) use mux::{Mux, Peer};
pub(crate) use names::{hostname, lan_ips};
pub(crate) use redirect::{Plain, to_https};

fn msg(code: &str, params: &[(&str, &str)]) -> String {
    anybot_core::render(anybot_core::Lang::ZhTw, &format!("err.{code}"), params)
}

impl TlsError {
    /// The API code and its `detail` parameter.
    pub(crate) fn parts(&self) -> (&'static str, String) {
        match self {
            Self::Make(e) => ("tls_make", e.to_string()),
            Self::Config(e) => ("tls_config", e.to_string()),
            Self::Pem { code, detail } => (code, detail.clone()),
            Self::Missing => ("tls_missing", String::new()),
            Self::Store(e) => ("internal", e.to_string()),
        }
    }
}

/// Why a certificate could not be made, stored or used.
#[derive(Debug, thiserror::Error)]
pub enum TlsError {
    /// The certificate library refused.
    #[error("{}", msg("tls_make", &[("detail", &.0.to_string())]))]
    Make(#[from] rcgen::Error),
    /// The database or the vault failed.
    #[error(transparent)]
    Store(#[from] anybot_store::Error),
    /// The TLS library refused the certificate and key.
    #[error("{}", msg("tls_config", &[("detail", &.0.to_string())]))]
    Config(#[from] rustls::Error),
    /// The text is not usable PEM; `code` is the catalog code, `detail` says why.
    #[error("{}", msg(code, &[("detail", detail)]))]
    Pem {
        /// Catalog code (`err.<code>`).
        code: &'static str,
        /// What the library said.
        detail: String,
    },
    /// There is no certificate yet.
    #[error("{}", msg("tls_missing", &[]))]
    Missing,
}

/// Whether https is on and the certificate in use. Cheap to clone; flipping
/// it takes effect on the next connection, no restart.
#[derive(Clone, Default)]
pub struct Tls {
    inner: Arc<Inner>,
}

#[derive(Default)]
struct Inner {
    enabled: AtomicBool,
    config: RwLock<Option<Arc<ServerConfig>>>,
    /// What hands are answered with (FR-mach-5), ready whether https is on or not.
    machine: RwLock<Option<Arc<ServerConfig>>>,
    names: Option<Vec<String>>,
}

impl std::fmt::Debug for Tls {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Tls")
            .field("enabled", &self.inner.enabled.load(Ordering::Relaxed))
            .finish_non_exhaustive()
    }
}

impl Tls {
    /// Whether plain-http visitors are sent to https.
    pub(crate) fn enabled(&self) -> bool {
        self.inner.enabled.load(Ordering::Relaxed)
    }

    /// The certificate to answer TLS connections with, if https is on.
    pub(crate) fn config(&self) -> Option<Arc<ServerConfig>> {
        self.inner
            .config
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    /// The certificate to answer a hand's TLS connection with.
    pub(crate) fn machine_config(&self) -> Option<Arc<ServerConfig>> {
        self.inner
            .machine
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    /// Make sure the authority and the site certificate exist and hands can
    /// connect over TLS, whether https is on or not.
    pub(crate) async fn refresh_machine(
        &self,
        db: &anybot_store::Db,
        vault: &anybot_store::Vault,
    ) -> Result<(), TlsError> {
        certs::ensure(db, vault, &self.names(), time::OffsetDateTime::now_utc()).await?;
        let config = certs::machine_config(db, vault).await?;
        *self
            .inner
            .machine
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(config);
        Ok(())
    }

    /// The names a site certificate must cover now.
    pub(crate) fn names(&self) -> Vec<String> {
        self.inner.names.clone().unwrap_or_else(names::detect)
    }

    /// Issue certificates for `names` instead of this machine's (tests have no fixed network).
    #[cfg(test)]
    pub(crate) fn with_names(names: Vec<String>) -> Self {
        Self {
            inner: Arc::new(Inner {
                names: Some(names),
                ..Inner::default()
            }),
        }
    }

    /// Turn https off: no certificate is offered and nobody is redirected.
    pub(crate) fn switch_off(&self) {
        self.inner.enabled.store(false, Ordering::Relaxed);
        *self
            .inner
            .config
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
    }

    fn switch_on(&self, config: Arc<ServerConfig>) {
        *self
            .inner
            .config
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(config);
        self.inner.enabled.store(true, Ordering::Relaxed);
    }

    /// Bring the running server in line with the `server.https` setting:
    /// when on, make sure the certificates exist and are fresh, then use them.
    /// If that fails https stays off, so the server remains reachable.
    pub(crate) async fn refresh(
        &self,
        db: &anybot_store::Db,
        vault: &anybot_store::Vault,
    ) -> Result<(), TlsError> {
        // hands always need the site certificate, whatever the https setting says
        self.refresh_machine(db, vault).await?;
        let (on, _) = db
            .get_setting("server.https", anybot_store::ViewCtx::default())
            .await?;
        if on != serde_json::Value::Bool(true) {
            self.switch_off();
            return Ok(());
        }
        let result = certs::ensure(db, vault, &self.names(), time::OffsetDateTime::now_utc()).await;
        let config = match result {
            Ok(()) => load_config(db, vault).await,
            Err(e) => Err(e),
        };
        match config {
            Ok(c) => {
                self.switch_on(c);
                Ok(())
            }
            Err(e) => {
                self.switch_off();
                Err(e)
            }
        }
    }
}

/// A certificate and key for a name, both PEM, issued by a root nobody trusts (tests).
#[cfg(test)]
pub(crate) fn own_pair_for_tests() -> (String, String) {
    let now = time::OffsetDateTime::now_utc();
    let root = authority::new_root("Test Root", now).unwrap();
    let site = authority::new_site(
        "Test Root",
        &root.key_pem,
        &["example.test".to_owned()],
        now,
    )
    .unwrap();
    (site.cert_pem, site.key_pem)
}
