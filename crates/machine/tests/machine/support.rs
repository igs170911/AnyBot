//! A host that listens on a real local port with TLS and WebSocket, serving connections with a [`Hub`].

use std::path::PathBuf;
use std::sync::Arc;

use anybot_machine::{Hub, Identity, Msg, Timing, link_of};
use anybot_store::Db;
use rcgen::{
    BasicConstraints, CertificateParams, DnType, ExtendedKeyUsagePurpose, IsCa, Issuer, KeyPair,
    KeyUsagePurpose, SanType,
};
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use rustls::{ServerConfig, SupportedProtocolVersion};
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
    let d = anybot_store::scratch::path("machine-tests", name);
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

fn server_config(c: &Certs, versions: &[&'static SupportedProtocolVersion]) -> Arc<ServerConfig> {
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
        ServerConfig::builder_with_provider(provider).with_protocol_versions(versions),
        "tls versions",
    );
    Arc::new(ok(
        builder.with_no_client_auth().with_single_cert(chain, key),
        "server config",
    ))
}

/// What the host of [`scripted`] does with one connection after its first message.
#[derive(Clone)]
pub enum Then {
    /// Say these texts and go on listening.
    Say(Vec<String>),
    /// Close the line.
    Close,
}

/// A host on this computer that does not follow the rules: what it says to its first, second… connection is given
/// (the last one goes on), over TLS of `versions`. Its address, and the first message of every connection.
pub async fn scripted(
    c: &Certs,
    versions: &[&'static SupportedProtocolVersion],
    script: Vec<Then>,
) -> (String, tokio::sync::mpsc::UnboundedReceiver<Option<Msg>>) {
    let listener = ok(TcpListener::bind("127.0.0.1:0").await, "bind");
    let addr = ok(listener.local_addr(), "addr").to_string();
    let acceptor = TlsAcceptor::from(server_config(c, versions));
    let (tx, heard) = tokio::sync::mpsc::unbounded_channel();
    tokio::spawn(async move {
        let mut n = 0;
        while let Ok((tcp, _)) = listener.accept().await {
            let Ok(tls) = acceptor.accept(tcp).await else {
                continue;
            };
            let Ok(ws) = tokio_tungstenite::accept_async(tls).await else {
                continue;
            };
            let mut link = link_of(ws);
            let first = link.rx.recv().await;
            if tx.send(first.as_deref().and_then(Msg::parse)).is_err() {
                return;
            }
            let then = script.get(n).or(script.last()).cloned();
            n += 1;
            if let Some(Then::Say(texts)) = then {
                tokio::spawn(async move {
                    for t in texts {
                        let _ = link.tx.send(t).await;
                    }
                    while link.rx.recv().await.is_some() {}
                });
            }
        }
    });
    (addr, heard)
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
    let acceptor = TlsAcceptor::from(server_config(c, rustls::DEFAULT_VERSIONS));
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
impl Rig {
    /// The host stops: its port is closed and its connections end.
    pub fn shut(&self) {
        self.task.abort();
    }
}

use anybot_machine::{Asker, Caps, Ended, Hand as Runner, HandRules, SessionCheck, pair};
use anybot_tools::{BoxFuture, Fills, Gate, PermitCheck, Tool, ToolContext, ToolOutput, guarded};
use serde_json::{Value, json};
use tokio::sync::watch;

type Body = Arc<dyn Fn(Value, ToolContext) -> BoxFuture<'static, ToolOutput> + Send + Sync>;

/// A tool made of a closure.
pub struct Fake {
    name: &'static str,
    body: Body,
}

impl Fake {
    pub fn tool<F>(name: &'static str, f: F) -> Arc<dyn Tool>
    where
        F: Fn(Value, ToolContext) -> BoxFuture<'static, ToolOutput> + Send + Sync + 'static,
    {
        Arc::new(Self {
            name,
            body: Arc::new(f),
        })
    }
}

impl Tool for Fake {
    fn name(&self) -> &str {
        self.name
    }
    fn description(&self) -> &str {
        "a test tool"
    }
    fn schema(&self) -> Value {
        json!({"type": "object", "properties": {}})
    }
    fn run(&self, args: Value, ctx: ToolContext) -> BoxFuture<'_, ToolOutput> {
        (self.body)(args, ctx)
    }
}

pub fn caps() -> Caps {
    Caps::here(false, false, true)
}

/// A host and a paired hand that is connected and running `tools`.
pub struct Connected {
    pub rig: Rig,
    pub machine: i64,
    pub stop: watch::Sender<bool>,
    pub _task: tokio::task::JoinHandle<Ended>,
    pub _hand: Hand,
    pub bot: i64,
    pub thread: i64,
    pub certs: Certs,
}

pub async fn connected(
    name: &str,
    timing: Timing,
    tools: impl FnOnce() -> Vec<Arc<dyn Tool>>,
) -> Connected {
    connected_with(name, timing, |check| guarded(tools(), &check)).await
}

/// Like [`connected`], with the tools made by `build` from the hand's permit check (tools that guard themselves).
pub async fn connected_with(
    name: &str,
    timing: Timing,
    build: impl FnOnce(Arc<dyn PermitCheck>) -> Vec<Arc<dyn Tool>>,
) -> Connected {
    connected_asking(name, timing, None, |check, _, _| build(check)).await
}

/// What the host answers a hand's questions with: its gate and its secrets.
pub type Answers = (Arc<dyn Gate>, Arc<dyn Fills>);

/// Like [`connected_with`], with the host answering the hand's questions from `answers`, and the hand's tools given the [`Asker`] they ask through and the [`HandRules`] their commands are closed by.
pub async fn connected_asking(
    name: &str,
    timing: Timing,
    answers: Option<Answers>,
    build: impl FnOnce(Arc<dyn PermitCheck>, Asker, Arc<HandRules>) -> Vec<Arc<dyn Tool>>,
) -> Connected {
    connected_checking(name, timing, (answers, None), build).await
}

/// Like [`connected_asking`], and the hand can be asked to check again what it can do.
pub async fn connected_checking(
    name: &str,
    timing: Timing,
    (answers, rechecker): (Option<Answers>, Option<Arc<dyn anybot_machine::Rechecker>>),
    build: impl FnOnce(Arc<dyn PermitCheck>, Asker, Arc<HandRules>) -> Vec<Arc<dyn Tool>>,
) -> Connected {
    connected_full(name, timing, (answers, rechecker, None, None), build).await
}

/// Like [`connected_checking`], and the host can watch the hand's screen through `live`.
pub async fn connected_live(name: &str, live: Arc<dyn anybot_machine::LiveScreen>) -> Connected {
    connected_full(
        name,
        Timing::default(),
        (None, None, Some(live), None),
        |_, _, _| Vec::new(),
    )
    .await
}

/// A hand whose browser has tabs the host can watch (and a browser tool that opens anything).
pub async fn connected_tabs(name: &str, tabs: Arc<dyn anybot_machine::LiveBrowser>) -> Connected {
    connected_full(
        name,
        Timing::default(),
        (None, None, None, Some(tabs)),
        |check, _, _| {
            let browser = Fake::tool("browser", |_, _| {
                Box::pin(async { anybot_tools::ToolOutput::ok("opened") })
            });
            anybot_tools::guarded(vec![browser], &check)
        },
    )
    .await
}

type Extras = (
    Option<Answers>,
    Option<Arc<dyn anybot_machine::Rechecker>>,
    Option<Arc<dyn anybot_machine::LiveScreen>>,
    Option<Arc<dyn anybot_machine::LiveBrowser>>,
);

async fn connected_full(
    name: &str,
    timing: Timing,
    (answers, rechecker, live, tabs): Extras,
    build: impl FnOnce(Arc<dyn PermitCheck>, Asker, Arc<HandRules>) -> Vec<Arc<dyn Tool>>,
) -> Connected {
    let setup = anybot_tools::test_support::setup(&format!("machine-{name}"), 0).await;
    ok(setup.db.ensure_host_name("main".into()).await, "host name");
    let certs = certs("Test Root");
    let rig = rig_with(setup.db.clone(), &certs, timing).await;
    if let Some((gate, fills)) = answers {
        let _ = rig.hub.clone().with_gate(gate).with_fills(fills);
    }
    let hand = hand(&format!("{name}-hand"));
    ok(rig.db.open_pair_code("123456").await, "code");
    let saved = ok(
        pair(
            &rig.addr,
            "123456",
            "nas",
            caps(),
            (&hand.db, &hand.vault, &hand.dir),
        )
        .await,
        "pair",
    );
    let key = ok(
        hand.vault
            .reveal_for_request(&hand.db, saved.key_secret_id)
            .await,
        "key",
    )
    .unwrap_or_default();
    let machine = saved.machine_id;
    let check = SessionCheck::default();
    let permit_check: Arc<dyn PermitCheck> = Arc::new(check.clone());
    let asker = Asker::default();
    let rules = Arc::new(HandRules::new(
        &hand.dir,
        std::env::home_dir().unwrap_or_default(),
    ));
    let tools = build(permit_check, asker.clone(), rules.clone());
    let mut runner = Runner::new(
        (saved, key, caps()),
        (hand.db.clone(), hand.dir.clone()),
        tools,
        (check, asker, rules),
        timing,
    );
    if let Some(r) = rechecker {
        runner = runner.with_rechecker(r);
    }
    if let Some(l) = live {
        runner = runner.with_live(l);
    }
    if let Some(l) = tabs {
        runner = runner.with_live_browser(l);
    }
    let (stop, stop_rx) = watch::channel(false);
    let task = tokio::spawn(async move { runner.run(stop_rx).await });
    let conn = Connected {
        rig,
        machine,
        stop,
        _task: task,
        _hand: hand,
        bot: setup.bot,
        thread: setup.thread,
        certs,
    };
    conn.wait_online().await;
    conn
}

impl Connected {
    pub async fn wait_online(&self) {
        for _ in 0..100 {
            if self.rig.hub.is_online(self.machine) {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        unreachable!("the hand never came online");
    }
}

impl Connected {
    /// What a tool of the host's thread runs with, and the stop switch.
    pub fn ctx(&self, call_id: &str) -> (ToolContext, watch::Sender<bool>) {
        let (tx, stop) = watch::channel(false);
        let ctx = ToolContext {
            db: self.rig.db.clone(),
            bot_id: self.bot,
            thread_id: self.thread,
            turn_id: 1,
            step: 1,
            call_id: call_id.into(),
            stop,
            permit: anybot_tools::Permit::unchecked(),
            sees: false,
            more: None,
        };
        (ctx, tx)
    }
}

impl Drop for Connected {
    fn drop(&mut self) {
        let _ = self.stop.send(true);
    }
}
