//! A host that listens on a real local port with TLS and WebSocket, serving connections with a [`Hub`].

use std::path::{Path, PathBuf};
use std::sync::Arc;

use anybot_machine::{Hub, Identity, Timing, link_of};
use anybot_store::Db;
use rcgen::{
    BasicConstraints, CertificateParams, DnType, ExtendedKeyUsagePurpose, IsCa, Issuer, KeyPair,
    KeyUsagePurpose, SanType,
};
use rustls::ServerConfig;
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use tokio::net::TcpListener;
use tokio_rustls::TlsAcceptor;

/// The value, or stop the test with `what` (helpers are not test functions to clippy, so no `unwrap`).
pub fn ok<T, E: std::fmt::Debug>(r: Result<T, E>, what: &str) -> T {
    match r {
        Ok(v) => v,
        Err(e) => unreachable!("{what}: {e:?}"),
    }
}

pub fn dir(name: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/machine-tests")
        .join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    ok(std::fs::create_dir_all(&d), "make the folder");
    d
}

/// An authority and a certificate for 127.0.0.1 that it signed.
#[derive(Clone)]
pub struct Certs {
    pub root_pem: String,
    pub site_pem: String,
    pub site_key_pem: String,
}

pub fn certs(cn: &str) -> Certs {
    let mut root = CertificateParams::default();
    root.distinguished_name.push(DnType::CommonName, cn);
    root.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    root.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];
    let root_key = ok(KeyPair::generate(), "root key");
    let root_cert = ok(root.self_signed(&root_key), "root cert");
    let issuer = Issuer::new(root, root_key);
    let mut site = CertificateParams::default();
    site.subject_alt_names = vec![SanType::IpAddress(std::net::Ipv4Addr::LOCALHOST.into())];
    site.key_usages = vec![
        KeyUsagePurpose::DigitalSignature,
        KeyUsagePurpose::KeyEncipherment,
    ];
    site.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
    let site_key = ok(KeyPair::generate(), "site key");
    let site_cert = ok(site.signed_by(&site_key, &issuer), "site cert");
    Certs {
        root_pem: root_cert.pem(),
        site_pem: site_cert.pem(),
        site_key_pem: site_key.serialize_pem(),
    }
}

fn server_config(c: &Certs) -> Arc<ServerConfig> {
    let chain: Vec<CertificateDer<'static>> = ok(
        CertificateDer::pem_slice_iter(c.site_pem.as_bytes()).collect::<Result<_, _>>(),
        "chain",
    );
    let key = ok(
        PrivateKeyDer::from_pem_slice(c.site_key_pem.as_bytes()),
        "key",
    );
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let builder = ok(
        ServerConfig::builder_with_provider(provider).with_safe_default_protocol_versions(),
        "tls versions",
    );
    Arc::new(ok(
        builder.with_no_client_auth().with_single_cert(chain, key),
        "server config",
    ))
}

/// A running host.
pub struct Rig {
    pub db: Db,
    pub hub: Hub,
    pub addr: String,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for Rig {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// Start a host with its own database and certificates.
pub async fn rig(name: &str, timing: Timing) -> Rig {
    let db = ok(Db::open(&dir(name)), "open");
    ok(db.ensure_host_name("main".into()).await, "host name");
    rig_with(db, &certs("Test Root"), timing).await
}

/// Start a host with `db` showing the certificates `c`.
pub async fn rig_with(db: Db, c: &Certs, timing: Timing) -> Rig {
    rig_on(db, c, timing, 0).await
}

/// Start a host on `port` (0 for any); its connections end when it is dropped.
pub async fn rig_on(db: Db, c: &Certs, timing: Timing, port: u16) -> Rig {
    let hub = Hub::new(
        db.clone(),
        Arc::new(anybot_tools::test_support::AcceptAll),
        timing,
    );
    let listener = ok(TcpListener::bind(("127.0.0.1", port)).await, "bind");
    let addr = ok(listener.local_addr(), "addr").to_string();
    let acceptor = TlsAcceptor::from(server_config(c));
    let ident = Identity {
        root_pem: c.root_pem.clone(),
        name: "main".into(),
    };
    let h = hub.clone();
    let task = tokio::spawn(async move {
        let mut sessions = tokio::task::JoinSet::new();
        loop {
            let Ok((tcp, _)) = listener.accept().await else {
                return;
            };
            let (acceptor, h, ident) = (acceptor.clone(), h.clone(), ident.clone());
            sessions.spawn(async move {
                let Ok(tls) = acceptor.accept(tcp).await else {
                    return;
                };
                let Ok(ws) = tokio_tungstenite::accept_async(tls).await else {
                    return;
                };
                h.serve(link_of(ws), ident).await;
            });
        }
    });
    Rig {
        db,
        hub,
        addr,
        task,
    }
}

/// A hand's own data folder: its database, vault and master key.
pub struct Hand {
    pub db: Db,
    pub vault: anybot_store::Vault,
    pub dir: PathBuf,
}

pub fn hand(name: &str) -> Hand {
    let dir = dir(name);
    ok(
        std::fs::write(dir.join("master.key"), "ab".repeat(32)),
        "master key",
    );
    Hand {
        db: ok(Db::open(&dir), "open the hand's database"),
        vault: anybot_store::Vault::for_data_dir(&dir),
        dir,
    }
}
