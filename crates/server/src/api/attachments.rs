//! `/api/attachments`: files given to a Bot with a message.

#[cfg(test)]
mod tests;

use anybot_store::{Attachment, NewEvent, image_mime};
use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path, Query, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::auth::password::random_hex;
use crate::error::ApiError;
use crate::state::AppState;

/// Largest file accepted, in bytes (50 MB).
pub const MAX_FILE_BYTES: usize = 50 * 1024 * 1024;
/// Longest file name kept, in characters.
const MAX_NAME_CHARS: usize = 200;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/attachments",
            post(upload).layer(DefaultBodyLimit::max(MAX_FILE_BYTES + 1024 * 1024)),
        )
        .route("/attachments/{id}", get(download))
}

/// How a stored file is described to the page and written into events.
pub(crate) fn view(a: &Attachment) -> Value {
    json!({ "id": a.id, "name": a.name, "bytes": a.bytes, "image": a.image, "mime": a.mime })
}

#[derive(Deserialize)]
struct UploadQuery {
    name: String,
    /// The Bot the file is for: its 「attachment」 rules are checked now.
    bot: Option<i64>,
}

/// Check a file name against the Bot's 「attachment」 rules (FR-chat-9). A
/// blocked file is refused with `gate:attachment_blocked:<rule>` and the
/// refusal is logged as a `gate.attachment_blocked` event.
pub(crate) async fn check_gate(state: &AppState, bot: i64, name: &str) -> Result<(), ApiError> {
    let Some(rule) = state.gate().attachment_blocked(bot, name).await else {
        return Ok(());
    };
    let mut event = NewEvent::new(
        "gate.attachment_blocked",
        "gate",
        json!({ "name": name, "rule": rule }).to_string(),
    );
    event.bot_id = Some(bot);
    let _ = state.db().append(event).await;
    Err(ApiError::bad_request(format!(
        "gate:attachment_blocked:{rule}"
    )))
}

/// Keep the file's bytes under a random name; the original name is only a label.
async fn upload(
    State(state): State<AppState>,
    Query(q): Query<UploadQuery>,
    body: Bytes,
) -> Result<Json<Value>, ApiError> {
    let name: String = q
        .name
        .chars()
        .filter(|c| !c.is_control() && *c != '/' && *c != '\\')
        .take(MAX_NAME_CHARS)
        .collect();
    let name = if name.trim().is_empty() {
        anybot_core::text(anybot_core::Lang::ZhTw, "default.file_name").to_owned()
    } else {
        name
    };
    if let Some(bot) = q.bot {
        check_gate(&state, bot, &name).await?;
    }
    if body.len() > MAX_FILE_BYTES {
        return Err(
            ApiError::coded(StatusCode::PAYLOAD_TOO_LARGE, "file_too_big").with(&[("name", &name)]),
        );
    }
    let mime = image_mime(&body);
    let a = Attachment {
        id: random_hex(16),
        name,
        bytes: body.len() as u64,
        mime: mime.unwrap_or("application/octet-stream").to_owned(),
        image: mime.is_some(),
    };
    state.db().add_attachment(a.clone(), body.to_vec()).await?;
    Ok(Json(view(&a)))
}

/// `filename*=UTF-8''…` of a name.
fn disposition(name: &str) -> String {
    let mut out = String::new();
    for b in name.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.".contains(&b) {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    format!("attachment; filename*=UTF-8''{out}")
}

/// The bytes back. Only pictures keep their type (the page shows them);
/// everything else is a plain download that a browser never runs.
async fn download(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Response, ApiError> {
    let not_found = || ApiError::missing("not_found_file");
    let a = state
        .db()
        .get_attachment(&id)
        .await?
        .ok_or_else(not_found)?;
    let data = state
        .db()
        .read_attachment(&id)
        .await?
        .ok_or_else(not_found)?;
    let mut res = data.into_response();
    let h = res.headers_mut();
    if let Ok(v) = HeaderValue::from_str(&a.mime) {
        h.insert(header::CONTENT_TYPE, v);
    }
    if let Ok(v) = HeaderValue::from_str(&disposition(&a.name)) {
        h.insert(header::CONTENT_DISPOSITION, v);
    }
    h.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    Ok(res)
}
