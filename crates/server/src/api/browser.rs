//! `/api/browser`: the browser profiles and which Bots may use them (FR-br-1, FR-br-2).

#[cfg(test)]
mod away_tests;
mod control;
mod live;
mod posts;
#[cfg(test)]
mod tests;

pub(super) use control::hold;
pub(super) use live::browser_machine;

use anybot_browser::Display;
use anybot_store::NewEvent;
use axum::extract::{Path, State};
use axum::routing::{get, put};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::error::ApiError;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .merge(live::routes())
        .merge(control::routes())
        .merge(posts::routes())
        .route("/browser", get(overview))
        .route("/browser/profiles", axum::routing::post(create))
        .route("/browser/profiles/{id}/bots", put(assign))
}

/// Whether a browser is installed, and the profiles with the Bots that may use each.
async fn overview(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let uses = state.db().browser_profile_uses().await?;
    let profiles: Vec<Value> = uses
        .iter()
        .map(|u| {
            json!({
                "id": u.profile.id,
                "name": u.profile.name,
                "created_ms": u.profile.created_ms,
                "bots": u.bots,
            })
        })
        .collect();
    // where the Bot's browser shows its windows: on a screen of its own, or headless and why (#532)
    let headless = match state.browser().display() {
        Display::Own => Value::Null,
        Display::Headless(why) => json!(why.code()),
    };
    let blocked = state.browser().blocked().map(|why| why.code());
    // whether the Bot drives the person's own Chrome (`null`: no desktop here, it has a browser of its own)
    let person_chrome = state.browser().person_chrome();
    Ok(Json(json!({
        "available": state.browser().executable().is_some(),
        "headless": headless,
        "blocked": blocked,
        "person_chrome": person_chrome,
        "profiles": profiles,
    })))
}

pub(super) async fn log(state: &AppState, action: &str, id: i64, name: &str) {
    let body = json!({ "action": action, "id": id, "name": name });
    // the event only tells other tabs to look again; the change is already made
    let _ = state
        .db()
        .append(NewEvent::new("browser.profile", "user", body.to_string()))
        .await;
}

#[derive(Deserialize)]
struct NewProfile {
    name: String,
}

async fn create(
    State(state): State<AppState>,
    Json(body): Json<NewProfile>,
) -> Result<Json<Value>, ApiError> {
    let p = state.db().create_browser_profile(&body.name).await?;
    log(&state, "create", p.id, &p.name).await;
    Ok(Json(
        json!({ "id": p.id, "name": p.name, "created_ms": p.created_ms, "bots": [] }),
    ))
}

#[derive(Deserialize)]
struct Bots {
    bots: Vec<i64>,
}

async fn assign(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(body): Json<Bots>,
) -> Result<Json<Value>, ApiError> {
    for bot in &body.bots {
        if state.db().get_bot(*bot).await?.is_none() {
            return Err(ApiError::missing("not_found_bot"));
        }
    }
    if !state
        .db()
        .set_browser_profile_bots(id, body.bots.clone())
        .await?
    {
        return Err(ApiError::missing("not_found_browser_profile"));
    }
    let name = state
        .db()
        .browser_profile_uses()
        .await?
        .into_iter()
        .find(|u| u.profile.id == id)
        .map(|u| u.profile.name)
        .unwrap_or_default();
    log(&state, "assign", id, &name).await;
    Ok(Json(json!({ "ok": true })))
}
