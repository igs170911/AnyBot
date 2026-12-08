//! `POST /api/machines/{id}/screen/stream`: the browser's WebRTC offer for the video of a machine's screen, and our
//! answer (FR-scr-14). The video itself goes over UDP; the person's input stays on the live WebSocket.

use std::net::IpAddr;
use std::sync::Arc;

use anybot_stream::Producer;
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

/// The addresses the video is announced as: the one the page reached this server by.
async fn addresses(headers: &HeaderMap) -> Vec<IpAddr> {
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
    match tokio::net::lookup_host((name, 0)).await {
        Ok(found) => found.map(|a| a.ip()).take(4).collect(),
        Err(_) => Vec::new(),
    }
}

fn stream_error(why: &str) -> ApiError {
    ApiError::bad("screen_stream").with(&[("why", why)])
}

async fn offer(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Query(viewer): Query<super::Viewer>,
    headers: HeaderMap,
    Json(body): Json<Offer>,
) -> Result<Json<Value>, ApiError> {
    let m = super::machine(&state, id).await?;
    let ready = super::live::readiness(&state, &m).await;
    if !ready.ready {
        return Err(ApiError::clash("screen_none"));
    }
    let ips = addresses(&headers).await;
    let video = state.video();
    // a Bot on a desktop of its own is seen there, under a key of that desktop
    let desk = super::desk_of(&state, &m, viewer.thread).await;
    let key = desk.as_ref().map_or(id, |(k, _)| *k);
    let producer: Arc<dyn Producer> = if let Some((_, backend)) = desk {
        let make = video
            .encoders
            .get()
            .await
            .map_err(|e| stream_error(&e.to_string()))?;
        Arc::new(LocalProducer { backend, make })
    } else if m.is_host {
        let make = video
            .encoders
            .get()
            .await
            .map_err(|e| stream_error(&e.to_string()))?;
        Arc::new(LocalProducer {
            backend: state.screen().backend().clone(),
            make,
        })
    } else {
        Arc::new(HandProducer {
            hub: state.hub().clone(),
            id,
            video: video.clone(),
        })
    };
    let viewer = video.streams.join(key, || producer);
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
        assert!(
            addresses(&with("localhost:7700"))
                .await
                .contains(&IpAddr::from([127, 0, 0, 1]))
        );
    }
}
