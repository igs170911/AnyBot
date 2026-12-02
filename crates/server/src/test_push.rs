//! A fake push service and fake browser subscriptions for the push tests (never a real service).

use std::sync::atomic::{AtomicU16, Ordering};
use std::sync::{Arc, Mutex};

use anybot_store::PushSub;
use aws_lc_rs::agreement::{ECDH_P256, PrivateKey};
use axum::Router;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::post;

use crate::push::unb64;

/// One request the fake service got.
#[derive(Debug, Clone)]
pub struct Hit {
    pub path: String,
    pub headers: HeaderMap,
    pub body_len: usize,
}

/// A push service on a local port that records requests and answers a set status.
#[derive(Clone)]
pub struct FakePush {
    pub base: String,
    pub hits: Arc<Mutex<Vec<Hit>>>,
    pub status: Arc<AtomicU16>,
}

type Shared = (Arc<Mutex<Vec<Hit>>>, Arc<AtomicU16>);

async fn take(
    State((hits, status)): State<Shared>,
    uri: axum::http::Uri,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> StatusCode {
    if let Ok(mut h) = hits.lock() {
        h.push(Hit {
            path: uri.path().to_owned(),
            headers,
            body_len: body.len(),
        });
    }
    StatusCode::from_u16(status.load(Ordering::Relaxed)).unwrap_or(StatusCode::CREATED)
}

impl FakePush {
    pub async fn start() -> Self {
        let hits = Arc::new(Mutex::new(Vec::new()));
        let status = Arc::new(AtomicU16::new(201));
        let app = Router::new()
            .route("/{*rest}", post(take))
            .with_state((hits.clone(), status.clone()));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });
        Self { base, hits, status }
    }

    pub fn count(&self) -> usize {
        self.hits.lock().unwrap().len()
    }

    pub fn last(&self) -> Hit {
        self.hits.lock().unwrap().last().cloned().unwrap()
    }
}

/// A subscription (browser keys included) pointing at `endpoint`.
pub fn sub_for(device: &str, endpoint: &str) -> PushSub {
    let ua = PrivateKey::generate(&ECDH_P256).unwrap();
    let public = ua.compute_public_key().unwrap();
    PushSub {
        device_id: device.to_owned(),
        endpoint: endpoint.to_owned(),
        p256dh: crate::push::b64(public.as_ref()),
        auth: crate::push::b64(&[7u8; 16]),
        done: true,
        ask: true,
        approve: true,
    }
}

/// The JSON body a browser sends to `PUT /api/push/subscription`.
pub fn subscribe_json(endpoint: &str) -> serde_json::Value {
    let s = sub_for("", endpoint);
    assert!(unb64(&s.p256dh).is_some());
    serde_json::json!({ "endpoint": s.endpoint, "keys": { "p256dh": s.p256dh, "auth": s.auth } })
}
