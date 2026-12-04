//! Pairing from the hand's side (FR-mach-4, FR-mach-5): meet the host, show the code, keep the key and the authority.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use anybot_store::{Db, Vault};
use rustls::ClientConfig;
use rustls::pki_types::ServerName;
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;
use tokio_tungstenite::client_async;

use crate::error::split_addr;
use crate::pin::{Recording, fingerprint, signed_by};
use crate::{Caps, JoinError, Link, Msg, Saved, link_of};

/// How long the host may take to answer.
pub const ANSWER_WAIT: Duration = Duration::from_secs(10);

/// Open a connection to the host's machine door with `config` deciding whom to trust.
pub async fn open(addr: &str, config: Arc<ClientConfig>) -> Result<Link, JoinError> {
    let (host, port) = split_addr(addr);
    let shown = format!("{host}:{port}");
    let unreachable = |why: String| JoinError::Unreachable {
        addr: shown.clone(),
        why,
    };
    let tcp = tokio::time::timeout(ANSWER_WAIT, TcpStream::connect((host.as_str(), port)))
        .await
        .map_err(|_| unreachable("timed out".to_owned()))?
        .map_err(|e| unreachable(e.to_string()))?;
    let name = ServerName::try_from(host.clone())
        .or_else(|_| ServerName::try_from("anybot".to_owned()))
        .map_err(|e| JoinError::Other(e.to_string()))?;
    let tls = TlsConnector::from(config)
        .connect(name, tcp)
        .await
        .map_err(|e| {
            // the host answers, but with a certificate this hand does not trust
            let text = e.to_string();
            if text.contains("certificate") || text.contains("UnknownIssuer") {
                JoinError::IdentityChanged
            } else {
                unreachable(text)
            }
        })?;
    let url = format!("wss://{shown}/api/machine/ws");
    let (ws, _) = client_async(url, tls)
        .await
        .map_err(|e| unreachable(e.to_string()))?;
    Ok(link_of(ws))
}

/// The next message, or why there is none.
pub async fn next_msg(link: &mut Link) -> Result<Msg, JoinError> {
    let got = tokio::time::timeout(ANSWER_WAIT, link.rx.recv())
        .await
        .map_err(|_| JoinError::Other("the host did not answer".to_owned()))?;
    let text = got.ok_or_else(|| JoinError::Other("the host closed the connection".to_owned()))?;
    Msg::parse(&text)
        .ok_or_else(|| JoinError::Other("the host sent something unreadable".to_owned()))
}

/// Pair with the host at `addr` using `code`, and keep the result in `dir` (the key in `vault`).
pub async fn pair(
    addr: &str,
    code: &str,
    name: &str,
    caps: Caps,
    (db, vault, dir): (&Db, &Vault, &Path),
) -> Result<Saved, JoinError> {
    let recording = Recording::new();
    let mut link = open(addr, recording.config()).await?;
    let mine = caps.version.clone();
    let hello = Msg::Pair {
        code: code.trim().to_owned(),
        name: name.to_owned(),
        caps,
    };
    if !link.send(&hello).await {
        return Err(JoinError::Other(
            "the host closed the connection".to_owned(),
        ));
    }
    match next_msg(&mut link).await? {
        Msg::Paired {
            machine_id,
            key,
            root_pem,
            host_name,
        } => {
            // the authority it hands over must be the one that signed the certificate just shown
            if !signed_by(&recording.seen(), &root_pem) {
                return Err(JoinError::IdentityChanged);
            }
            let secret = vault
                .put(db, "machine-key", &key)
                .await
                .map_err(|e| JoinError::Other(e.to_string()))?;
            let saved = Saved {
                host: addr.to_owned(),
                host_name,
                machine_id,
                fingerprint: fingerprint(&root_pem),
                root_pem,
                key_secret_id: secret,
            };
            saved
                .save(dir)
                .map_err(|e| JoinError::Other(e.to_string()))?;
            Ok(saved)
        }
        Msg::PairFailed { .. } => Err(JoinError::CodeRefused),
        Msg::Rejected { host_version, .. } => Err(JoinError::Update {
            mine,
            host: host_version,
        }),
        _ => Err(JoinError::Other(
            "the host sent something unexpected".to_owned(),
        )),
    }
}
