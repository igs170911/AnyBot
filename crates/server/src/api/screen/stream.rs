//! `POST /api/machines/{id}/screen/stream`: the browser's WebRTC offer for the video of a machine's screen, and our
//! answer (FR-scr-14). The video itself goes over UDP; a page it cannot reach takes it from `video` instead, and the
//! person's input stays on the live WebSocket.

use std::net::IpAddr;
use std::sync::Arc;

use anybot_stream::{Producer, Viewer};
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, header};
use axum::routing::post;
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::error::ApiError;
use crate::state::AppState;
use crate::video::{HandProducer, LocalProducer};

pub fn routes() -> Router<AppState> {
    Router::new().route("/machines/{id}/screen/stream", post(offer))
}

#[derive(Deserialize)]
struct Offer {
    sdp: String,
}

/// The most addresses announced: a computer with many container networks would make the browser try dozens.
const MOST: usize = 12;

/// The addresses the video is announced as: the one the page reached this server by, and for a page opened by a
/// name also this computer's own LAN and Tailscale addresses (the name may be a reverse proxy's or a public one's,
/// which passes on the page but not the video).
async fn addresses(headers: &HeaderMap) -> Vec<IpAddr> {
    addresses_with(headers, crate::tls::lan_ips).await
}

async fn addresses_with(headers: &HeaderMap, own: impl FnOnce() -> Vec<IpAddr>) -> Vec<IpAddr> {
    let host = headers
        .get(header::HOST)
        .and_then(|h| h.to_str().ok())
        .unwrap_or("localhost");
    let name = match host.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or(v6),
        None => host.rsplit_once(':').map_or(host, |(h, _)| h),
    };
    if let Ok(ip) = name.parse::<IpAddr>() {
        return vec![ip];
    }
    let mut ips = Vec::new();
    let found = tokio::net::lookup_host((name, 0)).await;
    let named = found.into_iter().flatten().map(|a| a.ip());
    for ip in named.chain(own()) {
        if !ips.contains(&ip) && ips.len() < MOST {
            ips.push(ip);
        }
    }
    ips
}

fn stream_error(why: &str) -> ApiError {
    ApiError::bad("screen_stream").with(&[("why", why)])
}

/// Start looking at the screen of machine `id` (for the conversation of `who`: at the desktop of its own a Bot works
/// on there), or the error the page shows.
pub(super) async fn join(
    state: &AppState,
    id: i64,
    who: &super::Viewer,
) -> Result<Viewer, ApiError> {
    let m = super::machine(state, id).await?;
    if !super::live::readiness(state, &m).await.ready {
        return Err(ApiError::clash("screen_none"));
    }
    let video = state.video();
    // a Bot on a desktop of its own is seen there, under a key of that desktop
    let desk = super::desk_of(state, &m, who.thread).await;
    let key = desk.as_ref().map_or(id, |(k, _)| *k);
    let local = match desk {
        Some((_, backend)) => Some(backend),
        None if m.is_host => Some(state.screen().backend().clone()),
        None => None,
    };
    let producer: Arc<dyn Producer> = match local {
        Some(backend) => {
            // a page left open must not keep a screen that went to sleep awake
            if !who.again {
                backend.wake();
            }
            let make = video.encoders.get().await;
            let make = make.map_err(|e| stream_error(&e.to_string()))?;
            Arc::new(LocalProducer::new(backend, make, key, video.clone()))
        }
        None => Arc::new(HandProducer {
            hub: state.hub().clone(),
            id,
            video: video.clone(),
        }),
    };
    Ok(video.streams.join(key, || producer))
}

async fn offer(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Query(viewer): Query<super::Viewer>,
    headers: HeaderMap,
    Json(body): Json<Offer>,
) -> Result<Json<Value>, ApiError> {
    let viewer = join(&state, id, &viewer).await?;
    let ips = addresses(&headers).await;
    let sdp = anybot_stream::answer(&body.sdp, viewer, &ips)
        .await
        .map_err(|e| stream_error(&e.to_string()))?;
    Ok(Json(json!({ "sdp": sdp })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn the_announced_address_is_the_one_the_page_used() {
        let with = |h: &str| {
            let mut m = HeaderMap::new();
            m.insert(header::HOST, h.parse().unwrap());
            m
        };
        let lan = IpAddr::from([192, 168, 1, 20]);
        assert_eq!(addresses(&with("192.168.1.20:7700")).await, vec![lan]);
        assert_eq!(
            addresses(&with("[::1]:7700")).await,
            vec![IpAddr::from([0u16, 0, 0, 0, 0, 0, 0, 1])]
        );
        let tailscale = IpAddr::from([100, 64, 0, 5]);
        // a name that is this computer, a proxy, or nothing at all: its own addresses are always there too
        let own = || vec![tailscale, lan];
        let named = addresses_with(&with("localhost:7700"), own).await;
        assert!(named.contains(&IpAddr::from([127, 0, 0, 1])), "{named:?}");
        for name in ["localhost:7700", "no..name:7700", "a-proxy.invalid"] {
            let ips = addresses_with(&with(name), own).await;
            assert!(ips.ends_with(&own()), "{name}: {ips:?}");
        }
        let many = || (0..99).map(|n| IpAddr::from([10, 0, 0, n])).collect();
        assert_eq!(addresses_with(&with("no..name"), many).await.len(), MOST);
    }
}
