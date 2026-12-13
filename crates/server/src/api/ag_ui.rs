//! `/api/ag-ui/threads/{id}/events`: AG-UI protocol adapter over AnyBot's canonical
//! thread event log (M5 U-7, INV-agui-2).

use anybot_core::ag_ui::map_event;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::error::ApiError;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new().route("/ag-ui/threads/{id}/events", get(events))
}

#[derive(Deserialize)]
struct AgUiQuery {
    run_id: Option<String>,
}

async fn events(
    State(s): State<AppState>,
    Path(thread_id): Path<i64>,
    Query(q): Query<AgUiQuery>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    s.db()
        .get_thread(thread_id)
        .await
        .map_err(|_| ApiError::internal())?
        .ok_or_else(|| ApiError::missing("not_found_thread"))?;

    let raw_events = s
        .db()
        .thread_history(thread_id)
        .await
        .map_err(|_| ApiError::internal())?;
    let run_id = q
        .run_id
        .filter(|r| !r.is_empty())
        .unwrap_or_else(|| format!("thread-{thread_id}"));

    let mapped: Vec<Value> = raw_events
        .iter()
        .filter_map(|ev| {
            let body = serde_json::from_str::<Value>(&ev.data.body).ok()?;
            let ag = map_event(&run_id, thread_id, &ev.data.kind, &body)?;
            Some(json!({
                "type": ag.event_type,
                "seq": ev.seq,
                "payload": ag.payload,
            }))
        })
        .collect();

    let wants_sse = headers
        .get(header::ACCEPT)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.contains("text/event-stream"));

    if wants_sse {
        let mut sse = String::new();
        for item in &mapped {
            sse.push_str("data: ");
            sse.push_str(&item.to_string());
            sse.push_str("\n\n");
        }
        return Ok((
            StatusCode::OK,
            [(header::CONTENT_TYPE, "text/event-stream; charset=utf-8")],
            sse,
        )
            .into_response());
    }

    Ok(Json(json!({
        "threadId": thread_id.to_string(),
        "runId": run_id,
        "events": mapped,
    }))
    .into_response())
}

#[cfg(test)]
mod tests;
