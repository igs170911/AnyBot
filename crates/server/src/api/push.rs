//! `/api/push/*`: the VAPID key, this device's push subscription and kinds, a test message, and presence.

#[cfg(test)]
mod tests;

use anybot_store::{Device, PushSub};
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post, put};
use axum::{Extension, Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::error::ApiError;
use crate::push::{self, Outcome, valid_endpoint};
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/push/key", get(key))
        .route(
            "/push/subscription",
            get(status).put(subscribe).delete(unsubscribe),
        )
        .route("/push/kinds", put(set_kinds))
        .route("/push/test", post(test))
        .route("/push/presence", put(presence))
}

fn map(e: &push::PushError) -> ApiError {
    eprintln!("push error: {e}");
    ApiError::internal()
}

#[derive(Deserialize)]
struct Keys {
    p256dh: String,
    auth: String,
}

#[derive(Deserialize)]
struct Kinds {
    done: bool,
    ask: bool,
    approve: bool,
}

#[derive(Deserialize)]
struct SubscribeBody {
    endpoint: String,
    keys: Keys,
    kinds: Option<Kinds>,
}

#[derive(Deserialize)]
struct PresenceBody {
    thread_id: Option<i64>,
}

fn kinds_json(sub: &PushSub) -> Value {
    json!({ "done": sub.done, "ask": sub.ask, "approve": sub.approve })
}

async fn key(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let v = push::vapid(state.db(), state.vault())
        .await
        .map_err(|e| map(&e))?;
    Ok(Json(json!({ "key": v.public })))
}

async fn status(
    State(state): State<AppState>,
    Extension(device): Extension<Device>,
) -> Result<Json<Value>, ApiError> {
    let sub = state.db().get_push_sub(&device.id).await?;
    Ok(Json(match sub {
        Some(s) => json!({ "subscribed": true, "endpoint": s.endpoint, "kinds": kinds_json(&s) }),
        None => {
            json!({ "subscribed": false, "kinds": { "done": true, "ask": true, "approve": true } })
        }
    }))
}

async fn subscribe(
    State(state): State<AppState>,
    Extension(device): Extension<Device>,
    Json(body): Json<SubscribeBody>,
) -> Result<Json<Value>, ApiError> {
    let ok = valid_endpoint(&body.endpoint)
        && push::unb64(&body.keys.p256dh).is_some_and(|k| k.len() == 65)
        && push::unb64(&body.keys.auth).is_some_and(|k| !k.is_empty());
    if !ok {
        return Err(ApiError::bad("bad_subscription"));
    }
    let old = state.db().get_push_sub(&device.id).await?;
    let (done, ask, approve) = match (&body.kinds, &old) {
        (Some(k), _) => (k.done, k.ask, k.approve),
        (None, Some(o)) => (o.done, o.ask, o.approve),
        (None, None) => (true, true, true),
    };
    let sub = PushSub {
        device_id: device.id,
        endpoint: body.endpoint,
        p256dh: body.keys.p256dh,
        auth: body.keys.auth,
        done,
        ask,
        approve,
    };
    let out = kinds_json(&sub);
    state.db().put_push_sub(sub).await?;
    Ok(Json(json!({ "subscribed": true, "kinds": out })))
}

async fn unsubscribe(
    State(state): State<AppState>,
    Extension(device): Extension<Device>,
) -> Result<Json<Value>, ApiError> {
    let found = state.db().delete_push_sub(&device.id).await?;
    Ok(Json(json!({ "subscribed": false, "was": found })))
}

async fn set_kinds(
    State(state): State<AppState>,
    Extension(device): Extension<Device>,
    Json(k): Json<Kinds>,
) -> Result<Json<Value>, ApiError> {
    let Some(mut sub) = state.db().get_push_sub(&device.id).await? else {
        return Err(ApiError::clash("push_off"));
    };
    (sub.done, sub.ask, sub.approve) = (k.done, k.ask, k.approve);
    let out = kinds_json(&sub);
    state.db().put_push_sub(sub).await?;
    Ok(Json(json!({ "kinds": out })))
}

async fn test(
    State(state): State<AppState>,
    Extension(device): Extension<Device>,
) -> Result<Json<Value>, ApiError> {
    let Some(sub) = state.db().get_push_sub(&device.id).await? else {
        return Err(ApiError::clash("push_off"));
    };
    let keys = push::vapid(state.db(), state.vault())
        .await
        .map_err(|e| map(&e))?;
    let lang = crate::lang::of_device(&state, &device.id).await;
    let payload = json!({
        "title": "AnyBot",
        "body": anybot_core::text(lang, "push.test_body"),
        "tag": "anybot-test",
        "url": "#/",
    })
    .to_string();
    match state
        .pusher()
        .send(&keys, &sub, payload.as_bytes(), Some("anybot-test"))
        .await
    {
        Outcome::Sent => Ok(Json(json!({ "sent": true }))),
        Outcome::Gone => {
            state.db().delete_push_endpoint(&sub.endpoint).await?;
            Err(ApiError::coded(StatusCode::GONE, "push_gone"))
        }
        Outcome::Failed => Err(ApiError::coded(StatusCode::BAD_GATEWAY, "push_refused")),
    }
}

async fn presence(
    State(state): State<AppState>,
    Extension(device): Extension<Device>,
    Json(body): Json<PresenceBody>,
) -> Json<Value> {
    // moving to another conversation lets the memory take in the one left (FR-mem-26)
    if let Some(left) = state.presence().report(&device.id, body.thread_id) {
        let curation = state.curation().clone();
        tokio::spawn(async move {
            if let Err(e) = curation.curate_if_worth(left).await {
                eprintln!("tidying the memory of thread {left} failed: {e}");
            }
        });
    }
    Json(json!({}))
}
