//! `/api/threads/{id}/surfaces`: native declarative UI surface persistence, projection,
//! and action dispatch backed by the thread event log (M4 U-4, U-5, U-6).

use std::collections::BTreeMap;

use anybot_core::ui_surface::{ActionKind, UiSurface, from_json};
use anybot_store::{Event, NewEvent};
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::error::ApiError;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/threads/{id}/surfaces", get(list).post(upsert))
        .route("/threads/{id}/surfaces/{surface_id}", delete(remove))
        .route(
            "/threads/{id}/surfaces/{surface_id}/actions",
            post(record_action),
        )
}

#[derive(Debug, Clone)]
struct Projected {
    surface: Value,
    revision: u32,
    actions: Vec<(String, String)>,
    state: Value,
    by_action: BTreeMap<String, Value>,
}

#[derive(Deserialize)]
struct ActionBody {
    action_id: String,
    #[serde(default)]
    client_action_id: String,
    revision: u32,
    #[serde(default)]
    payload: Value,
}

enum PriorAction {
    Same { seq: u64, kind: String },
    Conflict,
}

fn find_prior_action(
    events: &[Event],
    surface_id: &str,
    client_action_id: &str,
    action_id: &str,
    payload: &Value,
) -> Option<PriorAction> {
    for ev in events {
        if ev.data.kind != "ui.action.recorded" {
            continue;
        }
        let Ok(body) = serde_json::from_str::<Value>(&ev.data.body) else {
            continue;
        };
        if body.get("surface_id").and_then(Value::as_str) != Some(surface_id)
            || body.get("client_action_id").and_then(Value::as_str) != Some(client_action_id)
        {
            continue;
        }
        let same_action = body.get("action_id").and_then(Value::as_str) == Some(action_id);
        let same_payload = body.get("payload").unwrap_or(&Value::Null) == payload;
        if same_action && same_payload {
            let kind = body
                .get("kind")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            return Some(PriorAction::Same { seq: ev.seq, kind });
        }
        return Some(PriorAction::Conflict);
    }
    None
}

fn project(events: &[Event]) -> BTreeMap<String, Projected> {
    let mut map: BTreeMap<String, Projected> = BTreeMap::new();
    for ev in events {
        let Ok(body) = serde_json::from_str::<Value>(&ev.data.body) else {
            continue;
        };
        match ev.data.kind.as_str() {
            "ui.surface.created" | "ui.surface.updated" => {
                apply_surface(&mut map, &body);
            }
            "ui.surface.removed" => {
                if let Some(id) = body.get("surface_id").and_then(Value::as_str) {
                    map.remove(id);
                }
            }
            "ui.action.recorded" => {
                apply_action(&mut map, &body);
            }
            _ => {}
        }
    }
    map
}

fn apply_surface(map: &mut BTreeMap<String, Projected>, body: &Value) {
    let Some(spec) = body.get("spec") else {
        return;
    };
    let Ok(parsed) = from_json(spec) else {
        return;
    };
    let actions = parsed
        .actions
        .iter()
        .map(|a| (a.id.clone(), a.kind.as_str().to_owned()))
        .collect();
    let (prev_state, by_action) = map
        .remove(&parsed.surface_id)
        .map(|p| (p.state, p.by_action))
        .unwrap_or_else(|| (json!({}), BTreeMap::new()));
    map.insert(
        parsed.surface_id.clone(),
        Projected {
            surface: parsed.to_json(),
            revision: parsed.revision,
            actions,
            state: prev_state,
            by_action,
        },
    );
}

fn apply_action(map: &mut BTreeMap<String, Projected>, body: &Value) {
    let Some(id) = body.get("surface_id").and_then(Value::as_str) else {
        return;
    };
    let Some(entry) = map.get_mut(id) else {
        return;
    };
    if body.get("kind").and_then(Value::as_str) == Some(ActionKind::PersistState.as_str())
        && let Some(payload) = body.get("payload")
    {
        entry.state = payload.clone();
        if let Some(action) = body.get("action_id").and_then(Value::as_str) {
            entry.by_action.insert(action.to_owned(), payload.clone());
        }
    }
}

async fn emit_event(
    s: &AppState,
    thread_id: i64,
    bot_id: i64,
    kind: &str,
    body: Value,
) -> Result<u64, ApiError> {
    let mut ev = NewEvent::new(kind, "server", body.to_string());
    ev.thread_id = Some(thread_id);
    ev.bot_id = Some(bot_id);
    s.db().append(ev).await.map_err(|_| ApiError::internal())
}

async fn require_thread(s: &AppState, thread_id: i64) -> Result<i64, ApiError> {
    let thread = s
        .db()
        .get_thread(thread_id)
        .await
        .map_err(|_| ApiError::internal())?
        .ok_or_else(|| ApiError::missing("not_found_thread"))?;
    Ok(thread.bot_id)
}

async fn list(
    State(s): State<AppState>,
    Path(thread_id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    require_thread(&s, thread_id).await?;
    let events = s
        .db()
        .thread_history(thread_id)
        .await
        .map_err(|_| ApiError::internal())?;
    let projected = project(&events);
    let items: Vec<Value> = projected
        .into_values()
        .map(|p| {
            json!({
                "surface": p.surface,
                "state": p.state,
                "by_action": p.by_action,
            })
        })
        .collect();
    Ok(Json(json!({ "surfaces": items })))
}

async fn upsert(
    State(s): State<AppState>,
    Path(thread_id): Path<i64>,
    Json(raw): Json<Value>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let bot_id = require_thread(&s, thread_id).await?;
    let surface: UiSurface = match from_json(&raw) {
        Ok(valid) => valid,
        Err(err) => {
            let _ = emit_event(
                &s,
                thread_id,
                bot_id,
                "presentation.fallback",
                json!({
                    "kind": "surface",
                    "reason": err.to_string(),
                }),
            )
            .await;
            return Err(ApiError::bad_request(err.to_string()));
        }
    };
    let events = s
        .db()
        .thread_history(thread_id)
        .await
        .map_err(|_| ApiError::internal())?;
    let existing = project(&events);
    let (kind, body) = match existing.get(&surface.surface_id) {
        None => (
            "ui.surface.created",
            json!({
                "surface_id": surface.surface_id,
                "revision": surface.revision,
                "spec": surface.to_json(),
            }),
        ),
        Some(prev) if surface.revision > prev.revision => (
            "ui.surface.updated",
            json!({
                "surface_id": surface.surface_id,
                "revision": surface.revision,
                "base_revision": prev.revision,
                "spec": surface.to_json(),
            }),
        ),
        Some(prev) => {
            return Err(ApiError::conflict(format!(
                "surface revision {} must exceed current revision {}",
                surface.revision, prev.revision
            )));
        }
    };
    let seq = emit_event(&s, thread_id, bot_id, kind, body).await?;
    let _ = emit_event(
        &s,
        thread_id,
        bot_id,
        "presentation.rendered",
        json!({
            "surface_id": surface.surface_id,
            "kind": "surface",
            "reason": "validated_native_surface",
        }),
    )
    .await;
    Ok((
        StatusCode::CREATED,
        Json(json!({
            "seq": seq,
            "surface": surface.to_json(),
        })),
    ))
}

async fn remove(
    State(s): State<AppState>,
    Path((thread_id, surface_id)): Path<(i64, String)>,
) -> Result<Json<Value>, ApiError> {
    let bot_id = require_thread(&s, thread_id).await?;
    let seq = emit_event(
        &s,
        thread_id,
        bot_id,
        "ui.surface.removed",
        json!({ "surface_id": surface_id }),
    )
    .await?;
    Ok(Json(json!({ "seq": seq, "removed": true })))
}

async fn record_action(
    State(s): State<AppState>,
    Path((thread_id, surface_id)): Path<(i64, String)>,
    Json(body): Json<ActionBody>,
) -> Result<Json<Value>, ApiError> {
    let bot_id = require_thread(&s, thread_id).await?;
    let events = s
        .db()
        .thread_history(thread_id)
        .await
        .map_err(|_| ApiError::internal())?;
    let existing = project(&events);
    let entry = existing
        .get(&surface_id)
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "surface not found"))?;
    if body.revision != entry.revision {
        return Err(ApiError::conflict(format!(
            "stale action revision {} (current {})",
            body.revision, entry.revision
        )));
    }
    let Some((_, kind)) = entry.actions.iter().find(|(id, _)| id == &body.action_id) else {
        return Err(ApiError::bad_request("unknown action_id"));
    };
    if kind == ActionKind::ExternalEffect.as_str() {
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "external_effect requires PermissionGate approval; client confirmed flag is not accepted",
        ));
    }
    let client_action_id = if body.client_action_id.is_empty() {
        format!("{}:{}:{}", surface_id, body.action_id, body.revision)
    } else {
        body.client_action_id
    };
    if let Some(prior) = find_prior_action(
        &events,
        &surface_id,
        &client_action_id,
        &body.action_id,
        &body.payload,
    ) {
        return match prior {
            PriorAction::Same { seq, kind } => Ok(Json(json!({
                "seq": seq,
                "recorded": true,
                "idempotent_replay": true,
                "kind": kind,
            }))),
            PriorAction::Conflict => Err(ApiError::conflict(format!(
                "idempotency conflict for client_action_id '{client_action_id}'"
            ))),
        };
    }
    let seq = emit_event(
        &s,
        thread_id,
        bot_id,
        "ui.action.recorded",
        json!({
            "surface_id": surface_id,
            "action_id": body.action_id,
            "client_action_id": client_action_id,
            "kind": kind,
            "revision": body.revision,
            "payload": body.payload,
        }),
    )
    .await?;
    Ok(Json(json!({
        "seq": seq,
        "recorded": true,
        "kind": kind,
    })))
}

#[cfg(test)]
mod tests;
