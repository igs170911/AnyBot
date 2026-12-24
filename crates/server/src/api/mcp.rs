//! `/api/mcp`: the external MCP servers the person connected and which Bots may use them.

mod app;
#[cfg(test)]
mod app_tests;
mod check;
mod sign_in;
#[cfg(test)]
mod sign_in_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod turn_tests;

use anybot_store::{Db, McpPatch, McpRow, NewEvent};
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::error::ApiError;
use crate::state::AppState;

pub use sign_in::public_routes;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/mcp", get(list).post(create))
        .route("/mcp/{id}", axum::routing::patch(change).delete(remove))
        .route("/mcp/{id}/test", post(test))
        .route("/mcp/{id}/bots", put(set_bots))
        .merge(app::routes())
        .merge(sign_in::routes())
}

/// The error for a failed connection, with its code and parameters for the web.
pub(super) fn connect_error(e: &anybot_mcp::Error) -> ApiError {
    let status = match e {
        anybot_mcp::Error::BadConfig(_)
        | anybot_mcp::Error::Secret(_)
        | anybot_mcp::Error::BadUri(_) => StatusCode::BAD_REQUEST,
        // not 401: that would send the person to AnyBot's own login
        anybot_mcp::Error::SignIn | anybot_mcp::Error::Confirm(_) => StatusCode::CONFLICT,
        anybot_mcp::Error::NotForScreen(_) => StatusCode::FORBIDDEN,
        anybot_mcp::Error::SignInLost | anybot_mcp::Error::NoPage(_) => StatusCode::NOT_FOUND,
        anybot_mcp::Error::Connect(_)
        | anybot_mcp::Error::Timeout
        | anybot_mcp::Error::NoSignIn
        | anybot_mcp::Error::SignInFailed(_) => StatusCode::BAD_GATEWAY,
    };
    let (code, params) = e.code();
    let refs: Vec<(&str, &str)> = params.iter().map(|(k, v)| (*k, v.as_str())).collect();
    ApiError::coded(status, code).with(&refs)
}

/// How a server is doing: `connected`, `failed` (with the code and its parameters) or `idle` (not needed yet).
async fn status_of(state: &AppState, id: i64) -> Value {
    let st = state.mcp().status(id).await;
    if let Some(e) = st.failure.filter(|_| !st.connected) {
        let err = connect_error(&e);
        let (code, params) = e.code();
        let params: serde_json::Map<String, Value> = params
            .into_iter()
            .map(|(k, v)| (k.to_owned(), json!(v)))
            .collect();
        return json!({"state": "failed", "code": code, "params": params, "error": err.message(), "tools": st.tools});
    }
    let state_name = if st.connected { "connected" } else { "idle" };
    json!({"state": state_name, "tools": st.tools})
}

async fn view(state: &AppState, row: &McpRow, bots: Vec<i64>) -> Value {
    json!({
        "id": row.id,
        "name": row.name,
        "transport": row.transport,
        "command": row.command,
        "args": row.args,
        "env": row.env,
        "url": row.url,
        "headers": row.headers,
        "enabled": row.enabled,
        "signed_in": row.sign_in.is_some(),
        "created_ms": row.created_ms,
        "bots": bots,
        "status": status_of(state, row.id).await,
    })
}

/// Tell the other open pages that a server changed.
async fn changed(db: &Db, id: i64) {
    let e = NewEvent::new("mcp.changed", "user", json!({ "id": id }).to_string());
    let _ = db.append(e).await;
}

async fn list(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let rows = state.db().list_mcp_servers().await?;
    let links = state.db().mcp_links().await?;
    let mut out = Vec::new();
    for row in &rows {
        let bots = links
            .iter()
            .filter(|(s, _)| *s == row.id)
            .map(|(_, b)| *b)
            .collect();
        out.push(view(&state, row, bots).await);
    }
    Ok(Json(json!({ "servers": out })))
}

async fn create(
    State(state): State<AppState>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, ApiError> {
    let new = check::new_server(&body)?;
    let bots = check::bot_list(state.db(), body.get("bots")).await?;
    let row = state.db().add_mcp_server(new).await?;
    state.db().set_mcp_server_bots(row.id, bots.clone()).await?;
    changed(state.db(), row.id).await;
    Ok(Json(view(&state, &row, bots).await))
}

async fn change(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, ApiError> {
    let patch: McpPatch = check::patch(&body)?;
    if !state.db().update_mcp_server(id, patch).await? {
        return Err(ApiError::missing("not_found_mcp"));
    }
    // the next time a Bot needs it, it connects with the new setup
    state.mcp().forget(id).await;
    changed(state.db(), id).await;
    let Some(row) = state.db().get_mcp_server(id).await? else {
        return Err(ApiError::missing("not_found_mcp"));
    };
    let bots = state.db().mcp_server_bots(id).await?;
    Ok(Json(view(&state, &row, bots).await))
}

async fn remove(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    if !state.db().delete_mcp_server(id).await? {
        return Err(ApiError::missing("not_found_mcp"));
    }
    state.mcp().forget(id).await;
    changed(state.db(), id).await;
    Ok(Json(json!({ "ok": true })))
}

/// Connect now and list what the server offers.
async fn test(State(state): State<AppState>, Path(id): Path<i64>) -> Result<Json<Value>, ApiError> {
    let Some(row) = state.db().get_mcp_server(id).await? else {
        return Err(ApiError::missing("not_found_mcp"));
    };
    let offered = state.mcp().test(state.db(), &row).await;
    changed(state.db(), id).await;
    let tools = offered.map_err(|e| connect_error(&e))?;
    let tools: Vec<Value> = tools
        .iter()
        .map(|t| {
            let description = anybot_mcp::own_description(&t.description, &row.name);
            json!({"name": t.name, "description": description, "read_only": t.read_only})
        })
        .collect();
    Ok(Json(json!({ "ok": true, "tools": tools })))
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Bots {
    List(Vec<i64>),
    Object { bots: Vec<i64> },
}

async fn set_bots(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(body): Json<Bots>,
) -> Result<Json<Value>, ApiError> {
    let (Bots::List(ids) | Bots::Object { bots: ids }) = body;
    let ids = check::bot_list(state.db(), Some(&json!(ids))).await?;
    if !state.db().set_mcp_server_bots(id, ids.clone()).await? {
        return Err(ApiError::missing("not_found_mcp"));
    }
    changed(state.db(), id).await;
    Ok(Json(json!({ "bots": ids })))
}
