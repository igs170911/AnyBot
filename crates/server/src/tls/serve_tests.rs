//! Tests over real sockets: one port answers plain http and TLS.

use std::sync::Arc;

use anybot_store::Target;
use rustls::ClientConfig;
use rustls::pki_types::ServerName;
use serde_json::Value;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use super::certs;
use crate::AppState;
use crate::test_support::{temp_db, vault_of};

struct Running {
    state: AppState,
    port: u16,
    stop: tokio::sync::oneshot::Sender<()>,
    task: tokio::task::JoinHandle<()>,
}

async fn start(name: &str) -> Running {
    let db = temp_db(name);
    let names = ["mac", "mac.local", "localhost", "127.0.0.1", "::1"]
        .map(ToString::to_string)
        .to_vec();
    let state = AppState::new(db.clone(), vault_of(&db)).with_tls_names(names);
    let (listener, port) = crate::bind("127.0.0.1", 0).await.unwrap();
    let (stop, rx) = tokio::sync::oneshot::channel::<()>();
    let st = state.clone();
    let task = tokio::spawn(async move {
        let _ = crate::serve(listener, st, async {
            let _ = rx.await;
        })
        .await;
    });
    Running {
        state,
        port,
        stop,
        task,
    }
}

impl Running {
    async fn set_https(&self, on: bool) {
        let s = &self.state;
        s.db()
            .set_setting("server.https", Target::System, Value::Bool(on), "test")
            .await
            .unwrap();
        s.tls().refresh(s.db(), s.vault()).await.unwrap();
    }

    async fn finish(self) {
        let _ = self.stop.send(());
        let _ = self.task.await;
    }

    fn request(&self, path: &str) -> String {
        format!(
            "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\n\r\n",
            self.port
        )
    }

    async fn plain(&self, path: &str) -> Vec<u8> {
        let mut s = TcpStream::connect(("127.0.0.1", self.port)).await.unwrap();
        s.write_all(self.request(path).as_bytes()).await.unwrap();
        let mut out = Vec::new();
        let _ = s.read_to_end(&mut out).await;
        out
    }

    async fn secure(&self, client: Arc<ClientConfig>, path: &str) -> std::io::Result<String> {
        let tcp = TcpStream::connect(("127.0.0.1", self.port)).await?;
        let name = ServerName::try_from("localhost").unwrap();
        let mut s = tokio_rustls::TlsConnector::from(client)
            .connect(name, tcp)
            .await?;
        s.write_all(self.request(path).as_bytes()).await?;
        let mut out = Vec::new();
        let _ = s.read_to_end(&mut out).await;
        Ok(String::from_utf8_lossy(&out).into_owned())
    }
}

fn head(raw: &[u8]) -> String {
    String::from_utf8_lossy(raw).into_owned()
}

// FR-set-19
#[tokio::test]
async fn one_port_serves_both_and_redirects_plain_http_when_on() {
    let r = start("tls-wire").await;
    // https off: plain http is served normally
    let off = head(&r.plain("/api/auth/state").await);
    assert!(off.starts_with("HTTP/1.1 200"), "{off}");
    r.set_https(true).await;
    let on = head(&r.plain("/api/auth/state?x=1").await);
    assert!(on.starts_with("HTTP/1.1 308"), "{on}");
    let want = format!("location: https://127.0.0.1:{}/api/auth/state?x=1", r.port);
    assert!(on.to_lowercase().contains(&want), "{on}");
    // the root downloads stay on http
    let cer = r.plain("/anybot-root.cer").await;
    let text = head(&cer);
    assert!(text.starts_with("HTTP/1.1 200"), "{text}");
    assert!(text.contains("application/x-x509-ca-cert"));
    let body = &cer[cer.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4..];
    assert_eq!(body[0], 0x30, "DER starts with a SEQUENCE");
    // a client that trusts only the root gets through TLS on the same port
    let root = certs::root_pem(r.state.db()).await.unwrap().unwrap();
    let ok = r
        .secure(super::tests::client_trusting(&root), "/api/auth/state")
        .await;
    assert!(ok.unwrap().starts_with("HTTP/1.1 200"));
    // a client that does not trust it refuses
    let strict = super::tests::client_with(rustls::RootCertStore::empty());
    assert!(r.secure(strict, "/api/auth/state").await.is_err());
    // switching off needs no restart: plain works again, TLS is dropped
    r.set_https(false).await;
    let again = head(&r.plain("/api/auth/state").await);
    assert!(again.starts_with("HTTP/1.1 200"), "{again}");
    assert!(
        r.secure(super::tests::client_trusting(&root), "/api/auth/state")
            .await
            .is_err()
    );
    r.finish().await;
}
