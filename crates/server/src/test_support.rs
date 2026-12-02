//! Helpers shared by the tests of this crate: a temp database and a fake browser.

use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};

use anybot_store::{Db, FileSource, Vault};
use std::net::SocketAddr;

use axum::Router;
use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{HeaderMap, Method, Request, StatusCode, header};
use http_body_util::BodyExt;
use serde_json::Value;
use tower::ServiceExt;

use crate::auth::session::COOKIE;
use crate::{AppState, router};

static COUNTER: AtomicU32 = AtomicU32::new(0);

/// A fresh database in its own directory under `target/`.
pub fn temp_db(name: &str) -> Db {
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/server-tests")
        .join(format!("{name}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    Db::open(&dir).unwrap()
}

/// A vault whose master key is a file next to the database (never the real keyring).
pub fn vault_of(db: &Db) -> Vault {
    let dir = db.path().parent().unwrap_or_else(|| Path::new("."));
    Vault::new(std::sync::Arc::new(FileSource::new(dir)))
}

/// A fake browser: remembers the session cookie like a cookie jar.
pub struct Client {
    app: Router,
    pub db: anybot_store::Db,
    pub cookie: Option<String>,
    pub peer: SocketAddr,
}

pub struct Reply {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub json: Value,
    pub text: String,
}

impl Client {
    pub fn new(db: anybot_store::Db) -> Self {
        // No test scans a real network: only this machine, on a port nobody uses.
        let scan = crate::ScanConfig {
            port: 1,
            lan: false,
        };
        Self::with_state(
            db.clone(),
            AppState::new(db.clone(), vault_of(&db)).with_scan(scan),
        )
    }

    /// A fake browser on a server built from `state`.
    pub fn with_state(db: anybot_store::Db, state: AppState) -> Self {
        Self {
            app: router(state),
            db,
            cookie: None,
            peer: SocketAddr::from(([192, 168, 1, 10], 5000)),
        }
    }

    /// A client of a restarted server: same database, new process state.
    pub fn restarted(&self) -> Self {
        let mut c = Self::new(self.db.clone());
        c.cookie.clone_from(&self.cookie);
        c
    }

    /// A new client on a fresh database.
    pub fn fresh(name: &str) -> Self {
        Self::new(temp_db(name))
    }

    /// Another browser talking to the same server.
    pub fn another(&self) -> Self {
        Self {
            app: self.app.clone(),
            db: self.db.clone(),
            cookie: None,
            peer: self.peer,
        }
    }

    /// The same client, connecting from another address.
    pub fn at_ip(mut self, ip: [u8; 4]) -> Self {
        self.peer = SocketAddr::from((ip, 5000));
        self
    }

    pub async fn send(
        &mut self,
        method: Method,
        path: &str,
        body: Option<Value>,
        extra: &[(&str, &str)],
    ) -> Reply {
        let (type_, body) = match body {
            Some(v) => (Some("application/json"), Body::from(v.to_string())),
            None => (None, Body::empty()),
        };
        self.dispatch(method, path, type_, body, extra).await
    }

    /// Serve this client's app on a real loopback port: `(address, cookie header)`,
    /// for tests that talk raw HTTP and cut the connection.
    pub async fn listen(&self) -> (SocketAddr, String) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let app = self
            .app
            .clone()
            .into_make_service_with_connect_info::<SocketAddr>();
        tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });
        let cookie = format!("{COOKIE}={}", self.cookie.clone().unwrap_or_default());
        (addr, cookie)
    }

    /// Send raw bytes (an upload).
    pub async fn send_bytes(&mut self, method: Method, path: &str, bytes: Vec<u8>) -> Reply {
        let body = Body::from(bytes);
        self.dispatch(method, path, Some("application/octet-stream"), body, &[])
            .await
    }

    async fn dispatch(
        &mut self,
        method: Method,
        path: &str,
        content_type: Option<&str>,
        body: Body,
        extra: &[(&str, &str)],
    ) -> Reply {
        let mut req = Request::builder().method(method).uri(path);
        req = req.extension(ConnectInfo(self.peer));
        if let Some(c) = &self.cookie {
            req = req.header(header::COOKIE, format!("{COOKIE}={c}"));
        }
        for (k, v) in extra {
            req = req.header(*k, *v);
        }
        if let Some(t) = content_type {
            req = req.header(header::CONTENT_TYPE, t);
        }
        let res = self
            .app
            .clone()
            .oneshot(req.body(body).unwrap())
            .await
            .unwrap();
        let status = res.status();
        let headers = res.headers().clone();
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        for v in headers.get_all(header::SET_COOKIE) {
            let v = v.to_str().unwrap();
            if let Some(rest) = v.strip_prefix(&format!("{COOKIE}=")) {
                let token = rest.split(';').next().unwrap_or("");
                self.cookie = (!token.is_empty()).then(|| token.to_owned());
            }
        }
        let json = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        Reply {
            status,
            headers,
            json,
            text: String::from_utf8_lossy(&bytes).into_owned(),
        }
    }

    /// Send a GET and hand back the live response, for streams.
    pub async fn open(&self, path: &str, extra: &[(&str, &str)]) -> axum::response::Response {
        let mut req = Request::builder().uri(path);
        req = req.extension(ConnectInfo(self.peer));
        if let Some(c) = &self.cookie {
            req = req.header(header::COOKIE, format!("{COOKIE}={c}"));
        }
        for (k, v) in extra {
            req = req.header(*k, *v);
        }
        self.app
            .clone()
            .oneshot(req.body(Body::empty()).unwrap())
            .await
            .unwrap()
    }

    pub async fn get(&mut self, path: &str) -> Reply {
        self.send(Method::GET, path, None, &[]).await
    }

    pub async fn post(&mut self, path: &str, body: Value) -> Reply {
        self.send(Method::POST, path, Some(body), &[]).await
    }
}
