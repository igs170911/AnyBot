//! `/api/secrets`: list (never values), add, change, delete; the recovery key (show, acknowledge, restore).

mod csv;
mod import;

#[cfg(test)]
mod tests;

use std::net::SocketAddr;
use std::time::Instant;

use anybot_store::{KeyState, Kind, NewSecret, SecretInfo, SecretPatch};
use axum::extract::{ConnectInfo, Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::auth::password::verify_password;
use crate::error::ApiError;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/secrets", get(list).post(add))
        .route("/secrets/{id}", put(change).delete(remove))
        .route("/secrets/{id}/reveal", post(reveal))
        .route("/secrets/import", post(import::import))
        .route("/secrets/recovery/show", post(recovery_show))
        .route("/secrets/recovery/acknowledge", post(recovery_ack))
        .route("/secrets/recovery/restore", post(recovery_restore))
}

fn view(s: &SecretInfo) -> Value {
    json!({
        "id": s.id,
        "kind": s.kind,
        "name": s.name,
        "env_name": s.env_name,
        "hint": s.hint,
        "meta": s.meta,
        "bots": s.bots,
        "created_ms": s.created_ms,
        "updated_ms": s.updated_ms,
        "last_used": s.last_used.as_ref().map(|u| json!({
            "at_ms": u.at_ms, "by": u.by, "purpose": u.purpose,
        })),
        "used_by": s.used_by,
    })
}

async fn list(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let (db, vault) = (state.db(), state.vault());
    let locked = match vault.key_state(db).await? {
        KeyState::Ready => Value::Null,
        KeyState::Locked(why) => Value::String(why),
    };
    let secrets: Vec<Value> = vault.list_secrets(db).await?.iter().map(view).collect();
    Ok(Json(json!({
        "secrets": secrets,
        "locked": locked,
        "recovery_acknowledged": vault.recovery_acknowledged(db).await?,
    })))
}

#[derive(Deserialize)]
struct NewBody {
    kind: String,
    name: String,
    #[serde(default)]
    env_name: Option<String>,
    #[serde(default)]
    hint: String,
    #[serde(default)]
    bots: Vec<i64>,
    /// A service key's or command key's value.
    #[serde(default)]
    value: String,
    /// The fields of a login, card or contact.
    #[serde(default)]
    fields: Option<Value>,
}

async fn add(
    State(state): State<AppState>,
    Json(body): Json<NewBody>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let kind = Kind::parse(&body.kind).ok_or_else(|| ApiError::bad("bad_secret_kind"))?;
    let new = NewSecret {
        kind,
        name: body.name,
        env_name: body.env_name,
        hint: body.hint,
        bots: body.bots,
        value: value_text(kind, body.value, body.fields),
    };
    let vault = state.vault();
    let id = vault.add_secret(state.db(), new).await?;
    let info = vault.secret_info(state.db(), id).await?;
    Ok((
        StatusCode::CREATED,
        Json(json!({ "secret": info.as_ref().map(view) })),
    ))
}

/// The single string the store takes: the value itself, or the JSON of the fields.
fn value_text(kind: Kind, value: String, fields: Option<Value>) -> String {
    match (kind.is_structured(), fields) {
        (true, Some(f)) => f.to_string(),
        (true, None) => String::new(),
        (false, _) => value,
    }
}

#[derive(Deserialize)]
struct PatchBody {
    name: Option<String>,
    env_name: Option<String>,
    hint: Option<String>,
    bots: Option<Vec<i64>>,
    value: Option<String>,
    fields: Option<Value>,
}

async fn change(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(body): Json<PatchBody>,
) -> Result<Json<Value>, ApiError> {
    let patch = SecretPatch {
        name: body.name,
        env_name: body.env_name,
        hint: body.hint,
        bots: body.bots,
        value: body.fields.map(|f| f.to_string()).or(body.value),
    };
    let vault = state.vault();
    if !vault.update_secret(state.db(), id, patch).await? {
        return Err(ApiError::missing("not_found_secret"));
    }
    let info = vault.secret_info(state.db(), id).await?;
    Ok(Json(json!({ "secret": info.as_ref().map(view) })))
}

async fn remove(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    if state.vault().delete_secret(state.db(), id).await? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiError::missing("not_found_secret"))
    }
}

#[derive(Deserialize)]
struct ShowBody {
    #[serde(default)]
    password: String,
}

/// The login password again, with the same lockout as logging in.
async fn confirm_password(
    state: &AppState,
    peer: SocketAddr,
    password: String,
) -> Result<(), ApiError> {
    let ip = peer.ip();
    if let Some(secs) = state.lockout().remaining(ip, Instant::now()) {
        return Err(ApiError::locked(secs));
    }
    let Some(phc) = state.db().password_hash().await? else {
        return Err(ApiError::clash("password_unset"));
    };
    let ok = tokio::task::spawn_blocking(move || verify_password(&password, &phc))
        .await
        .map_err(|_| ApiError::internal())?;
    if ok {
        state.lockout().succeeded(ip);
        return Ok(());
    }
    Err(match state.lockout().failed(ip, Instant::now()) {
        Some(secs) => ApiError::locked(secs),
        None => ApiError::coded(StatusCode::UNAUTHORIZED, "wrong_password"),
    })
}

/// The value, after the login password was typed again (same lockout as logging in).
async fn reveal(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    Path(id): Path<i64>,
    Json(body): Json<ShowBody>,
) -> Result<Json<Value>, ApiError> {
    confirm_password(&state, peer, body.password).await?;
    let shown = state
        .vault()
        .reveal_for_user(state.db(), id)
        .await?
        .ok_or_else(|| ApiError::missing("not_found_secret"))?;
    Ok(Json(json!({
        "value": shown.value,
        "totp_code": shown.totp_code,
        "totp_left": shown.totp_left,
    })))
}

/// The 24 words. The first time (before the user said they saved them) no
/// password is asked, because the user has just set it; afterwards it is.
async fn recovery_show(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    Json(body): Json<ShowBody>,
) -> Result<Json<Value>, ApiError> {
    let (db, vault) = (state.db(), state.vault());
    if vault.recovery_acknowledged(db).await? {
        confirm_password(&state, peer, body.password).await?;
    }
    let words = vault.recovery_words(db).await?;
    Ok(Json(
        json!({ "words": words.split(' ').collect::<Vec<_>>() }),
    ))
}

async fn recovery_ack(State(state): State<AppState>) -> Result<StatusCode, ApiError> {
    state.vault().acknowledge_recovery(state.db()).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct RestoreBody {
    words: String,
}

async fn recovery_restore(
    State(state): State<AppState>,
    Json(body): Json<RestoreBody>,
) -> Result<StatusCode, ApiError> {
    state
        .vault()
        .restore_from_words(state.db(), &body.words)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
