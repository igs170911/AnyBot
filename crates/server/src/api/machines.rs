//! `/api/machines` and the door hands come in by: pairing codes, and the WebSocket of `anybot join`.

use anybot_machine::{Identity, Link};
use axum::extract::State;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::http::{HeaderMap, header};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Json, Router};
use rand_core::{OsRng, RngCore};
use serde_json::{Value, json};
use tokio::sync::mpsc;

use crate::error::ApiError;
use crate::state::AppState;
use crate::tls::root_pem;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/machine/ws", get(ws))
        .route("/machines/pair-code", post(pair_code))
}

/// Who the host is, for a hand that pairs.
async fn identity(state: &AppState) -> Result<Identity, ApiError> {
    let root = root_pem(state.db())
        .await
        .map_err(|_| ApiError::internal())?
        .ok_or_else(ApiError::internal)?;
    let name = state
        .db()
        .list_machines()
        .await?
        .into_iter()
        .find(|m| m.is_host)
        .map(|m| m.name)
        .unwrap_or_default();
    Ok(Identity {
        root_pem: root,
        name,
    })
}

/// The WebSocket of a hand: pairing, or the live session.
async fn ws(
    State(state): State<AppState>,
    upgrade: WebSocketUpgrade,
) -> Result<Response, ApiError> {
    let host = identity(&state).await?;
    Ok(upgrade.on_upgrade(move |socket| async move {
        state.hub().serve(pump(socket), host).await;
    }))
}

/// Carry an axum WebSocket as a [`Link`].
fn pump(mut socket: WebSocket) -> Link {
    let (in_tx, rx) = mpsc::channel::<String>(256);
    let (tx, mut out_rx) = mpsc::channel::<String>(256);
    tokio::spawn(async move {
        loop {
            tokio::select! {
                got = socket.recv() => match got {
                    Some(Ok(Message::Text(t))) => {
                        if in_tx.send(t.as_str().to_owned()).await.is_err() {
                            break;
                        }
                    }
                    Some(Ok(Message::Close(_)) | Err(_)) | None => break,
                    Some(Ok(_)) => {}
                },
                out = out_rx.recv() => match out {
                    Some(text) => {
                        if socket.send(Message::Text(text.into())).await.is_err() {
                            break;
                        }
                    }
                    None => {
                        let _ = socket.send(Message::Close(None)).await;
                        break;
                    }
                },
            }
        }
    });
    Link { rx, tx }
}

/// The address a hand should dial: the one this page was opened with, or a LAN address when it was `localhost`.
fn dial_address(state: &AppState, headers: &HeaderMap) -> String {
    let host = headers
        .get(header::HOST)
        .and_then(|h| h.to_str().ok())
        .unwrap_or_default();
    let (name, port) = anybot_machine::split_addr(host);
    let loopback = name == "localhost"
        || name
            .parse::<std::net::IpAddr>()
            .is_ok_and(|ip| ip.is_loopback());
    let name = if loopback || name.is_empty() {
        state
            .tls()
            .names()
            .into_iter()
            .find(|n| {
                n.parse::<std::net::Ipv4Addr>()
                    .is_ok_and(|ip| !ip.is_loopback())
            })
            .unwrap_or(name)
    } else {
        name
    };
    if port == anybot_machine::DEFAULT_PORT {
        name
    } else {
        format!("{name}:{port}")
    }
}

/// 管理 › 機器 › 加一台: a new pairing code (the one before it stops working) and the command to run there.
async fn pair_code(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let code = format!("{:06}", OsRng.next_u32() % 1_000_000);
    let expires_ms = state.db().open_pair_code(&code).await?;
    let address = dial_address(&state, &headers);
    Ok(Json(json!({
        "code": code,
        "expires_ms": expires_ms,
        "command": format!("anybot join {address} {code}"),
    })))
}

#[cfg(test)]
mod tests;
