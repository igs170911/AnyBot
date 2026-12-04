//! `/api/machines` and the door hands come in by: pairing codes, and the WebSocket of `anybot join`.

use anybot_machine::{Identity, Link};
use anybot_store::{Machine, machine_ref};
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, State};
use axum::http::{HeaderMap, header};
use axum::response::Response;
use axum::routing::{get, patch, post};
use axum::{Json, Router};
use rand_core::{OsRng, RngCore};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::mpsc;

use crate::error::ApiError;
use crate::state::AppState;
use crate::tls::root_pem;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/machine/ws", get(ws))
        .route("/machines", get(list))
        .route("/machines/pair-code", post(pair_code))
        .route("/machines/{id}", patch(edit).delete(remove))
        .route("/machines/{id}/screen/retry", post(screen_retry))
        .route(
            "/threads/{id}/machine",
            get(thread_machine).put(switch_thread_machine),
        )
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
    let (media_in, media_rx) = mpsc::channel::<Vec<u8>>(8);
    let (media_tx, mut media_out) = mpsc::channel::<Vec<u8>>(8);
    tokio::spawn(async move {
        loop {
            tokio::select! {
                got = socket.recv() => match got {
                    Some(Ok(Message::Text(t))) => {
                        if in_tx.send(t.as_str().to_owned()).await.is_err() {
                            break;
                        }
                    }
                    Some(Ok(Message::Binary(b))) => {
                        if media_in.send(b.to_vec()).await.is_err() {
                            break;
                        }
                    }
                    Some(Ok(Message::Close(_)) | Err(_)) | None => break,
                    Some(Ok(_)) => {}
                },
                Some(video) = media_out.recv() => {
                    if socket.send(Message::Binary(video.into())).await.is_err() {
                        break;
                    }
                }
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
    Link {
        rx,
        tx,
        media_rx,
        media_tx,
    }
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

/// A machine as the pages show it.
async fn shown(state: &AppState, m: &Machine) -> Value {
    let online = m.is_host || state.hub().is_online(m.id);
    let caps = if m.is_host {
        let screen = state.screen().backend();
        Some(crate::screen_here::caps_now(state.engine().available(), screen.as_ref()).await)
    } else {
        anybot_machine::Caps::from_json(&m.caps_json)
    };
    json!({
        "id": m.id,
        "ref": machine_ref(m.id),
        "name": m.name,
        "alias": m.alias,
        "is_host": m.is_host,
        "online": online,
        "caps": caps,
        "version": m.version,
        "needs_update": m.needs_update,
        "last_seen_ms": if m.is_host { Some(anybot_machine::now_ms()) } else { m.last_seen_ms },
        "fingerprint": m.fingerprint,
    })
}

/// 管理 › 機器: the host and every hand, with who is online (FR-mach-7).
async fn list(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let all = state.db().list_machines().await?;
    let mut machines = Vec::new();
    for m in &all {
        machines.push(shown(&state, m).await);
    }
    Ok(Json(json!({
        "machines": machines,
        "host_version": env!("CARGO_PKG_VERSION"),
    })))
}

#[derive(Deserialize)]
struct Edit {
    name: Option<String>,
    alias: Option<String>,
}

/// Whether `text` is already another machine's name or alias, ignoring case.
fn taken(all: &[Machine], me: i64, text: &str) -> bool {
    let want = text.trim().to_lowercase();
    !want.is_empty()
        && all.iter().filter(|m| m.id != me).any(|m| {
            m.name.to_lowercase() == want || (!m.alias.is_empty() && m.alias.to_lowercase() == want)
        })
}

/// Rename a machine or give it an alias (FR-mach-3, FR-mach-12).
async fn edit(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(e): Json<Edit>,
) -> Result<Json<Value>, ApiError> {
    let all = state.db().list_machines().await?;
    let m = all
        .iter()
        .find(|m| m.id == id)
        .ok_or_else(|| ApiError::missing("not_found_machine"))?;
    let name = e
        .name
        .map_or_else(|| m.name.clone(), |n| n.trim().to_owned());
    let alias = e
        .alias
        .map_or_else(|| m.alias.clone(), |a| a.trim().to_owned());
    if name.is_empty() || name.chars().count() > 60 || alias.chars().count() > 60 {
        return Err(ApiError::bad("machine_name_bad"));
    }
    if taken(&all, id, &name) || taken(&all, id, &alias) || name.eq_ignore_ascii_case(&alias) {
        return Err(ApiError::clash("machine_name_taken"));
    }
    state.db().rename_machine(id, name, alias).await?;
    let _ = state.hub().changed(id);
    let now = state.db().get_machine(id).await?;
    Ok(Json(match now {
        Some(m) => shown(&state, &m).await,
        None => Value::Null,
    }))
}

/// 管理 › 機器 › 重試: get the screen tool of this computer or of a hand ready again, and say how it stands (FR-scr-24).
async fn screen_retry(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    let m = state
        .db()
        .get_machine(id)
        .await?
        .ok_or_else(|| ApiError::missing("not_found_machine"))?;
    if m.is_host {
        let screen = state.screen().backend();
        screen.recheck().await;
    } else if let Err(why) = state.hub().recheck(id).await {
        return Err(ApiError::new(axum::http::StatusCode::BAD_GATEWAY, why));
    }
    let now = state.db().get_machine(id).await?.unwrap_or(m);
    Ok(Json(shown(&state, &now).await))
}

/// Remove a hand: its key stops working at once, the line is cut and what it was running ends (FR-mach-9).
async fn remove(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    if id == anybot_store::HOST_ID {
        return Err(ApiError::bad("machine_host_fixed"));
    }
    if !state.db().remove_machine(id).await? {
        return Err(ApiError::missing("not_found_machine"));
    }
    state.hub().remove(id);
    let _ = state.hub().changed(id);
    Ok(Json(json!({ "ok": true })))
}

/// The machines a conversation can work on and the one it works on now (輸入框上方「在 ○○ 上」).
async fn thread_machine(
    State(state): State<AppState>,
    Path(thread): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    let t = state
        .db()
        .get_thread(thread)
        .await?
        .ok_or_else(|| ApiError::missing("not_found_thread"))?;
    let current = state.db().machine_of_thread(thread, t.bot_id).await?;
    let all = state.db().list_machines().await?;
    let mut machines = Vec::new();
    for m in &all {
        machines.push(shown(&state, m).await);
    }
    Ok(Json(json!({ "current": current, "machines": machines })))
}

#[derive(Deserialize)]
struct Switch {
    machine: i64,
}

/// The person picks the machine of a conversation; the chat says so like it does when the Bot switches.
async fn switch_thread_machine(
    State(state): State<AppState>,
    Path(thread): Path<i64>,
    Json(s): Json<Switch>,
) -> Result<Json<Value>, ApiError> {
    let db = state.db();
    let t = db
        .get_thread(thread)
        .await?
        .ok_or_else(|| ApiError::missing("not_found_thread"))?;
    let m = db
        .get_machine(s.machine)
        .await?
        .ok_or_else(|| ApiError::missing("not_found_machine"))?;
    if !m.is_host && !state.hub().is_online(m.id) {
        return Err(ApiError::clash("machine_offline"));
    }
    if db.machine_of_thread(thread, t.bot_id).await? != m.id {
        db.set_thread_machine(thread, Some(m.id)).await?;
        let body = json!({ "text": anybot_core::coded("machine_switched", &[("name", &m.name)]) });
        let mut e = anybot_store::NewEvent::new("chat.notice", "user", body.to_string());
        e.bot_id = Some(t.bot_id);
        e.thread_id = Some(thread);
        db.append(e).await?;
    }
    thread_machine(State(state), Path(thread)).await
}

#[cfg(test)]
mod tests;
