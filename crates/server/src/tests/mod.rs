//! In-process tests of the API: requests go straight into the router.

mod auth;
mod devices;
mod events;
mod guard;
mod providers;
mod settings;
mod static_files;

use std::net::SocketAddr;

use axum::Router;
use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{HeaderMap, Method, Request, StatusCode, header};
use http_body_util::BodyExt;
use serde_json::Value;
use tower::ServiceExt;

use crate::session::COOKIE;
use crate::{AppState, router};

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
        Self {
            app: router(AppState::new(db.clone())),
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
        Self::new(crate::test_support::temp_db(name))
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
        let mut req = Request::builder().method(method).uri(path);
        req = req.extension(ConnectInfo(self.peer));
        if let Some(c) = &self.cookie {
            req = req.header(header::COOKIE, format!("{COOKIE}={c}"));
        }
        for (k, v) in extra {
            req = req.header(*k, *v);
        }
        let body = match body {
            Some(v) => {
                req = req.header(header::CONTENT_TYPE, "application/json");
                Body::from(v.to_string())
            }
            None => Body::empty(),
        };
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
