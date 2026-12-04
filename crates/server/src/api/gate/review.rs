//! The user's side of the rules about text: say yes or no to a candidate, take a rule back to
//! its last version, and 「試試看」 for a text (09-2 FR-rule-8, 9, 10).

use anybot_core::{Ctx, TextRule, apply};
use anybot_store::{GateRule, engine_rule};
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{check_bot, code, map, view};
use crate::error::ApiError;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/gate/rules/{id}/one", get(one))
        .route("/gate/rules/{id}/accept", post(accept))
        .route("/gate/rules/{id}/dismiss", post(dismiss))
        .route("/gate/rules/{id}/restore", post(restore))
        .route("/gate/try_text", post(try_text))
}

fn gone() -> ApiError {
    ApiError::new(StatusCode::NOT_FOUND, "gate:no_rule")
}

async fn find(state: &AppState, id: i64) -> Result<GateRule, ApiError> {
    let owner = state
        .db()
        .gate_rule_owner(id)
        .await
        .map_err(map)?
        .ok_or_else(gone)?;
    state
        .db()
        .gate_all_rules(owner)
        .await
        .map_err(map)?
        .into_iter()
        .find(|r| r.id == id)
        .ok_or_else(gone)
}

async fn one(State(state): State<AppState>, Path(id): Path<i64>) -> Result<Json<Value>, ApiError> {
    Ok(Json(view(&find(&state, id).await?)))
}

async fn accept(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    let r = state
        .db()
        .gate_accept_rule(id)
        .await
        .map_err(map)?
        .ok_or_else(gone)?;
    Ok(Json(view(&r)))
}

async fn dismiss(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    let r = state
        .db()
        .gate_dismiss_rule(id)
        .await
        .map_err(map)?
        .ok_or_else(gone)?;
    Ok(Json(view(&r)))
}

async fn restore(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    let r = state.db().gate_restore_rule(id).await.map_err(map)?;
    r.map(|r| Json(view(&r))).ok_or_else(|| code("no_earlier"))
}

#[derive(Deserialize)]
struct TryText {
    bot: i64,
    /// The moment: `message`, `after` or `reply`.
    phase: String,
    text: String,
    /// The user's message the rules read, for the wish for Simplified Chinese.
    #[serde(default)]
    user: String,
}

/// What the rules of a moment make of a sample text: the result, and what each rule did.
async fn try_text(
    State(state): State<AppState>,
    Json(body): Json<TryText>,
) -> Result<Json<Value>, ApiError> {
    check_bot(&state, body.bot).await?;
    if body.text.trim().is_empty() || body.text.chars().count() > 20_000 {
        return Err(code("bad_target"));
    }
    let rules: Vec<TextRule> = state
        .db()
        .gate_text_rules(body.bot)
        .await
        .map_err(map)?
        .iter()
        .map(engine_rule)
        .collect();
    let ctx = Ctx {
        user: &body.user,
        unverified: false,
    };
    let got = apply(&rules, &body.phase, &body.text, &ctx);
    let hits: Vec<Value> = got
        .hits
        .iter()
        .map(|h| {
            let (from, to) = h.change.clone().unzip();
            json!({ "rule": h.rule, "how": h.how, "from": from, "to": to })
        })
        .collect();
    Ok(Json(json!({
        "text": got.text, "hits": hits, "retry": got.retry, "ask": got.ask,
        "flags": got.flags,
        "errors": got.errors.iter().map(|(r, e)| json!({ "rule": r, "error": e })).collect::<Vec<_>>(),
    })))
}
