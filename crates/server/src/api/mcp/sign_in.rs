//! Signing in to an MCP server with one press: `POST /api/mcp/sign-in` gives the service's page to open, the
//! service sends the person back to `/oauth/callback`, and the tokens go to the vault.
//!
//! The way back is always `http://localhost:<port>`: the services accept that address from any program and
//! refuse the plain address of a home network. When AnyBot runs on another computer the browser cannot open
//! it, so the person pastes the address it tried into the dialog (`POST /api/mcp/sign-in/back`).

use anybot_core::{Lang, text};
use anybot_mcp::Target;
use anybot_store::{McpRow, NewMcp};
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{changed, check, connect_error, view};
use crate::error::ApiError;
use crate::state::AppState;
use crate::tls::lang_of;

/// Where a service sends the person back to.
const BACK: &str = "/oauth/callback";

pub(super) fn routes() -> Router<AppState> {
    Router::new()
        .route("/mcp/sign-in", post(begin))
        .route("/mcp/sign-in/back", post(pasted))
        .route("/mcp/sign-in/{key}", get(state_of))
}

/// `/oauth/callback`: open to anyone, it does something only with the key of a sign-in on its way.
pub fn public_routes() -> Router<AppState> {
    Router::new().route(BACK, get(came_back))
}

/// The server a sign-in is for: one the person has (`id`), or a new one.
async fn target(state: &AppState, body: &Value) -> Result<Target, ApiError> {
    if let Some(id) = body.get("id").and_then(Value::as_i64) {
        let row = state.db().get_mcp_server(id).await?;
        let row = row.ok_or_else(|| ApiError::missing("not_found_mcp"))?;
        return Ok(Target {
            id: Some(id),
            name: row.name,
            url: row.url,
        });
    }
    let mut wanted = body.clone();
    wanted["transport"] = json!("http");
    let new = check::new_server(&wanted)?;
    Ok(Target {
        id: None,
        name: new.name,
        url: new.url,
    })
}

/// The page to open, and the key to ask after this sign-in with.
async fn begin(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<Json<Value>, ApiError> {
    let target = target(&state, &body).await?;
    let (_, port) = crate::reach::reach(&state, &headers);
    let back = format!("http://localhost:{port}{BACK}");
    let ins = state.mcp().sign_ins();
    let (page, key) = ins
        .begin(target, &back)
        .await
        .map_err(|e| connect_error(&e))?;
    Ok(Json(json!({ "page": page, "key": key })))
}

/// The server that is signed in, `null` while the person is still at the service.
async fn state_of(
    State(state): State<AppState>,
    Path(key): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let server = state.mcp().sign_ins().server(&key);
    let server = server.ok_or_else(|| connect_error(&anybot_mcp::Error::SignInLost))?;
    Ok(Json(json!({ "server": server })))
}

/// A new server for `target`: under its name, or with a number behind it when that is taken. The only Bot
/// there is gets it; with more the person picks.
async fn add(state: &AppState, target: &Target) -> Result<McpRow, ApiError> {
    let taken = state.db().list_mcp_servers().await?;
    let free = |n: &String| taken.iter().all(|r| r.name != *n);
    let name = std::iter::once(target.name.clone())
        .chain((2..).map(|n| format!("{}-{n}", target.name)))
        .find(free)
        .unwrap_or_default();
    let new = NewMcp {
        name,
        transport: "http".to_owned(),
        command: String::new(),
        args: Vec::new(),
        env: json!({}),
        url: target.url.clone(),
        headers: json!({}),
        enabled: true,
    };
    let row = state.db().add_mcp_server(new).await?;
    let bots = state.db().list_bots(false).await?;
    let mut bots = bots.iter().filter(|b| b.kind == "bot");
    if let (Some(only), None) = (bots.next(), bots.next()) {
        state
            .db()
            .set_mcp_server_bots(row.id, vec![only.id])
            .await?;
    }
    Ok(row)
}

/// The person came back at `url`: trade the code for tokens and keep them with the server.
async fn land(state: &AppState, url: &str) -> Result<i64, ApiError> {
    let ins = state.mcp().sign_ins();
    let (key, target, tokens) = ins.finish(url).await.map_err(|e| connect_error(&e))?;
    let row = match target.id {
        None => add(state, &target).await?,
        Some(id) => {
            let row = state.db().get_mcp_server(id).await?;
            // INV-mcp-2: moved to another address meanwhile, so these tokens are not for it
            row.filter(|r| r.url == target.url)
                .ok_or_else(|| ApiError::missing("not_found_mcp"))?
        }
    };
    let name = format!("mcp {} sign-in", row.name);
    let vault = state.vault();
    if !vault
        .set_mcp_sign_in(state.db(), row.id, &name, &tokens)
        .await?
    {
        return Err(ApiError::missing("not_found_mcp"));
    }
    state.mcp().forget(row.id).await;
    ins.landed(&key, row.id);
    changed(state.db(), row.id).await;
    Ok(row.id)
}

#[derive(Deserialize)]
struct Pasted {
    url: String,
}

/// The address the browser could not open, pasted by the person.
async fn pasted(
    State(state): State<AppState>,
    Json(body): Json<Pasted>,
) -> Result<Json<Value>, ApiError> {
    let id = land(&state, body.url.trim()).await?;
    let row = state.db().get_mcp_server(id).await?;
    let row = row.ok_or_else(|| ApiError::missing("not_found_mcp"))?;
    let bots = state.db().mcp_server_bots(id).await?;
    Ok(Json(view(&state, &row, bots).await))
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// The page the person ends on.
fn page(lang: Lang, status: StatusCode, title: &str, line: &str) -> Response {
    let tag = if lang == Lang::En { "en" } else { "zh-Hant" };
    let (title, line) = (escaped(title), escaped(line));
    let html = format!(
        "<!doctype html><html lang=\"{tag}\"><meta charset=\"utf-8\"><meta name=\"viewport\" \
         content=\"width=device-width\"><title>{title}</title><style>:root{{color-scheme:light dark}}\
         body{{font:16px/1.6 system-ui,sans-serif;max-width:28rem;margin:20vh auto;padding:0 1.5rem}}\
         h1{{font-size:1.5rem}}</style><h1>{title}</h1><p>{line}</p></html>"
    );
    let headers = [
        (header::CONTENT_TYPE, "text/html; charset=utf-8"),
        (header::CACHE_CONTROL, "no-store"),
        (header::REFERRER_POLICY, "no-referrer"),
        (
            header::CONTENT_SECURITY_POLICY,
            "default-src 'none'; style-src 'unsafe-inline'",
        ),
    ];
    (status, headers, html).into_response()
}

async fn came_back(State(state): State<AppState>, headers: HeaderMap, uri: Uri) -> Response {
    let lang = lang_of(&headers);
    let url = format!("http://localhost{uri}");
    match land(&state, &url).await {
        Ok(_) => page(
            lang,
            StatusCode::OK,
            text(lang, "mcp.back.done"),
            text(lang, "mcp.back.done_text"),
        ),
        Err(e) => page(
            lang,
            StatusCode::BAD_REQUEST,
            text(lang, "mcp.back.failed"),
            &e.message_in(lang),
        ),
    }
}
