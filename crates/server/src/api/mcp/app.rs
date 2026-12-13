//! The screens of MCP Apps in the chat: their page, the tools of their own server they may call, resources they
//! read, and the context they leave for the model's next turn.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use anybot_store::{McpRow, NewEvent};
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use rand_core::{OsRng, RngCore};
use serde::Deserialize;
use serde_json::{Value, json};

use super::connect_error;
use crate::error::ApiError;
use crate::state::AppState;

/// Longest context a screen leaves for the model, in characters.
const CONTEXT_MAX: usize = 4_000;

/// How long a one-time MCP app approval token remains valid.
const APPROVAL_TTL: Duration = Duration::from_secs(300);

struct PendingApproval {
    server_id: i64,
    tool: String,
    args: Value,
    expires_at: Instant,
}

fn approvals() -> &'static Mutex<HashMap<String, PendingApproval>> {
    static TOKENS: OnceLock<Mutex<HashMap<String, PendingApproval>>> = OnceLock::new();
    TOKENS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn issue_approval(server_id: i64, tool: &str, args: &Value) -> String {
    let mut raw = [0u8; 24];
    OsRng.fill_bytes(&mut raw);
    let mut token = String::with_capacity(48);
    for b in raw {
        use std::fmt::Write as _;
        let _ = write!(&mut token, "{b:02x}");
    }
    let now = Instant::now();
    let mut map = approvals().lock().unwrap_or_else(PoisonError::into_inner);
    map.retain(|_, v| v.expires_at > now);
    map.insert(
        token.clone(),
        PendingApproval {
            server_id,
            tool: tool.to_owned(),
            args: args.clone(),
            expires_at: now + APPROVAL_TTL,
        },
    );
    token
}

fn consume_approval(token: &str, server_id: i64, tool: &str, args: &Value) -> bool {
    let now = Instant::now();
    let mut map = approvals().lock().unwrap_or_else(PoisonError::into_inner);
    map.retain(|_, v| v.expires_at > now);
    let Some(entry) = map.remove(token) else {
        return false;
    };
    entry.server_id == server_id && entry.tool == tool && entry.args == *args
}

pub(super) fn routes() -> Router<AppState> {
    Router::new()
        .route("/mcp/{id}/ui", get(page))
        .route("/mcp/{id}/app/call", post(call))
        .route("/mcp/{id}/app/read", post(read))
        .route("/threads/{tid}/app-context", post(context))
}

/// The server, which must be switched on for a screen to use it.
async fn server(state: &AppState, id: i64) -> Result<McpRow, ApiError> {
    let row = state
        .db()
        .get_mcp_server(id)
        .await?
        .ok_or_else(|| ApiError::missing("not_found_mcp"))?;
    if !row.enabled {
        return Err(ApiError::coded(StatusCode::CONFLICT, "mcp_app_server_off"));
    }
    Ok(row)
}

#[derive(Deserialize)]
struct PageQuery {
    uri: String,
    /// The server's own name of the tool the screen shows, for `toolInfo`.
    tool: Option<String>,
}

/// `GET /api/mcp/{id}/ui?uri=ui://…`: the page, its CSP and permissions, and the entry of the tool it shows.
async fn page(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Query(q): Query<PageQuery>,
) -> Result<Json<Value>, ApiError> {
    let row = server(&state, id).await?;
    let mcp = state.mcp();
    let page = mcp
        .page(state.db(), &row, &q.uri)
        .await
        .map_err(|e| connect_error(&e))?;
    let tool = match &q.tool {
        Some(t) => mcp.tool_entry(state.db(), &row, t).await.ok().flatten(),
        None => None,
    };
    Ok(Json(json!({
        "html": page.html,
        "csp": page.csp,
        "permissions": page.permissions,
        "prefers_border": page.prefers_border,
        "tool": tool,
    })))
}

#[derive(Deserialize)]
struct CallBody {
    tool: String,
    #[serde(default)]
    arguments: Value,
    /// Legacy boolean flag — ignored for authorization; a server-issued `approval_token` is required.
    #[serde(default, rename = "confirmed")]
    _confirmed: bool,
    /// One-time approval token issued by the server on a `mcp_app_confirm` response.
    #[serde(default)]
    approval_token: Option<String>,
    /// The conversation the screen is in: the call is written there.
    thread_id: Option<i64>,
}

/// `POST /api/mcp/{id}/app/call`: a screen calls a tool of its own server; the answer is the `tools/call` result.
async fn call(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(body): Json<CallBody>,
) -> Result<Json<Value>, ApiError> {
    let row = server(&state, id).await?;
    let verified = match body.approval_token.as_deref() {
        Some(tok) => {
            if !consume_approval(tok, row.id, &body.tool, &body.arguments) {
                return Err(ApiError::coded(
                    StatusCode::FORBIDDEN,
                    "mcp_app_tool_refused",
                ));
            }
            true
        }
        None => false,
    };
    let done = state
        .mcp()
        .app_call(
            state.db(),
            &row,
            &body.tool,
            body.arguments.clone(),
            verified,
        )
        .await;
    let code = done.as_ref().err().map(|e| e.code().0);
    // asking for the person's yes is not a call yet
    if code != Some("mcp_app_confirm")
        && let Some(tid) = body.thread_id
    {
        let mut note = json!({
            "server_id": row.id,
            "server": row.name,
            "tool": body.tool,
            "ok": done.is_ok(),
            "confirmed": verified,
        });
        if let Some(c) = code {
            note["code"] = json!(c);
        }
        write(&state, tid, "mcp.app_call", note).await?;
    }
    match done {
        Ok(v) => Ok(Json(v)),
        Err(anybot_mcp::Error::Confirm(tool_name)) => {
            let token = issue_approval(row.id, &body.tool, &body.arguments);
            Err(ApiError::coded(StatusCode::CONFLICT, "mcp_app_confirm")
                .with(&[("tool", &tool_name), ("approval_token", &token)]))
        }
        Err(e) => Err(connect_error(&e)),
    }
}

#[derive(Deserialize)]
struct ReadBody {
    uri: String,
}

/// `POST /api/mcp/{id}/app/read`: `resources/read` on the screen's own server.
async fn read(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(body): Json<ReadBody>,
) -> Result<Json<Value>, ApiError> {
    let row = server(&state, id).await?;
    state
        .mcp()
        .read(state.db(), &row, &body.uri)
        .await
        .map(Json)
        .map_err(|e| connect_error(&e))
}

/// Write an event of a screen into its conversation.
async fn write(state: &AppState, tid: i64, kind: &str, body: Value) -> Result<(), ApiError> {
    let thread = state
        .db()
        .get_thread(tid)
        .await?
        .ok_or_else(|| ApiError::missing("not_found_thread"))?;
    let mut e = NewEvent::new(kind, "user", body.to_string());
    e.thread_id = Some(thread.id);
    e.bot_id = Some(thread.bot_id);
    state.db().append(e).await?;
    Ok(())
}

/// What a screen's context says, as one short text: its text blocks, then its structured data.
pub(crate) fn context_text(content: &Value, structured: &Value) -> String {
    let mut parts: Vec<String> = content
        .as_array()
        .into_iter()
        .flatten()
        .filter(|b| b["type"] == "text")
        .filter_map(|b| b["text"].as_str())
        .map(str::to_owned)
        .collect();
    if structured.is_object() {
        parts.push(structured.to_string());
    }
    parts.join("\n").chars().take(CONTEXT_MAX).collect()
}

#[derive(Deserialize)]
struct ContextBody {
    server_id: i64,
    tool: String,
    #[serde(default)]
    content: Value,
    #[serde(default, rename = "structuredContent")]
    structured: Value,
}

/// `POST /api/threads/{tid}/app-context`: a screen's `ui/update-model-context`; the newest per app goes to the
/// model with the next message.
async fn context(
    State(state): State<AppState>,
    Path(tid): Path<i64>,
    Json(body): Json<ContextBody>,
) -> Result<Json<Value>, ApiError> {
    let row = state
        .db()
        .get_mcp_server(body.server_id)
        .await?
        .ok_or_else(|| ApiError::missing("not_found_mcp"))?;
    let text = context_text(&body.content, &body.structured);
    let note = json!({"server_id": row.id, "server": row.name, "tool": body.tool, "text": text});
    write(&state, tid, "mcp.app_context", note).await?;
    Ok(Json(json!({ "ok": true })))
}
