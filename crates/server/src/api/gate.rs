//! `/api/gate`: the permission rules of each Bot (and the template new Bots
//! copy), the 「試試看」 box, answers to approval cards, and the sandbox list.
//!
//! Errors are codes after `gate:` (for example `gate:bad_target`); the web
//! turns them into words.

mod review;
#[cfg(test)]
mod review_tests;
#[cfg(test)]
mod tests;

use anybot_core::capabilities::{CapabilityId, CapabilityLevel};
use anybot_gate::{Choice, Judgement, TryInput};
use anybot_store::{Device, Error, GATE_TEMPLATE, GateRule, Hook, NewGateRule, ViewCtx};
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::routing::{get, post, put};
use axum::{Extension, Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::error::ApiError;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/gate/rules", get(list).post(add))
        .route("/gate/rules/{id}", put(update).delete(remove))
        .route("/gate/capabilities", get(capabilities).put(set_capability))
        .route("/gate/open", get(open_bots))
        .route("/gate/try", post(try_it))
        .route("/gate/answer", post(answer))
        .route("/gate/sandbox", get(sandbox))
        .route("/gate/sandbox/status", get(sandbox_status))
        .merge(review::routes())
}

fn code(c: &str) -> ApiError {
    ApiError::bad_request(format!("gate:{c}"))
}

fn map(e: Error) -> ApiError {
    match e {
        Error::BadRule(c) => code(&c),
        other => other.into(),
    }
}

fn view(r: &GateRule) -> Value {
    json!({
        "id": r.id, "bot_id": r.bot_id, "category": r.category, "action": r.action,
        "target": r.target, "machine": r.machine, "result": r.result, "note": r.note,
        "enabled": r.enabled, "hits": r.hits, "last_hit_ms": r.last_hit_ms,
        "phase": r.hook.phase, "how": r.hook.how, "replace": r.hook.replace,
        "status": r.hook.status, "version": r.hook.version, "can_restore": !r.hook.prev.is_empty(),
        "cases": r.hook.cases,
    })
}

/// A Bot that exists, or 0 for the template.
async fn check_bot(state: &AppState, id: i64) -> Result<(), ApiError> {
    if id == GATE_TEMPLATE || state.db().get_bot(id).await?.is_some() {
        return Ok(());
    }
    Err(ApiError::new(StatusCode::NOT_FOUND, "gate:no_bot"))
}

#[derive(Deserialize)]
struct BotQuery {
    bot: i64,
    machine: Option<String>,
}

async fn list(
    State(state): State<AppState>,
    Query(q): Query<BotQuery>,
) -> Result<Json<Value>, ApiError> {
    check_bot(&state, q.bot).await?;
    let rules = state.db().gate_all_rules(q.bot).await.map_err(map)?;
    let views: Vec<Value> = rules.iter().map(view).collect();
    Ok(Json(json!({ "rules": views })))
}

#[derive(Deserialize)]
struct RuleBody {
    category: String,
    action: String,
    target: String,
    #[serde(default = "every_machine")]
    machine: String,
    result: String,
    #[serde(default)]
    note: String,
    #[serde(default = "yes")]
    enabled: bool,
    #[serde(default = "before")]
    phase: String,
    #[serde(default)]
    how: String,
    #[serde(default)]
    replace: String,
    #[serde(default = "active")]
    status: String,
    #[serde(default)]
    cases: Vec<String>,
}

fn before() -> String {
    "before".into()
}

fn active() -> String {
    "active".into()
}

fn every_machine() -> String {
    "*".into()
}

fn yes() -> bool {
    true
}

impl From<RuleBody> for NewGateRule {
    fn from(b: RuleBody) -> Self {
        Self {
            category: b.category,
            action: b.action,
            target: b.target.trim().to_owned(),
            machine: b.machine.trim().to_owned(),
            result: b.result,
            note: b.note,
            enabled: b.enabled,
            hook: Hook {
                phase: b.phase,
                how: b.how,
                replace: b.replace,
                status: b.status,
                cases: b.cases,
                ..Hook::default()
            },
        }
    }
}

async fn add(
    State(state): State<AppState>,
    Query(q): Query<BotQuery>,
    Json(body): Json<RuleBody>,
) -> Result<Json<Value>, ApiError> {
    check_bot(&state, q.bot).await?;
    let r = state
        .db()
        .gate_add_rule(q.bot, body.into())
        .await
        .map_err(map)?;
    Ok(Json(view(&r)))
}

async fn update(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(body): Json<RuleBody>,
) -> Result<Json<Value>, ApiError> {
    let r = state
        .db()
        .gate_update_rule(id, body.into())
        .await
        .map_err(map)?;
    r.map(|r| Json(view(&r)))
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "gate:no_rule"))
}

async fn remove(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    if !state.db().gate_delete_rule(id).await.map_err(map)? {
        return Err(ApiError::new(StatusCode::NOT_FOUND, "gate:no_rule"));
    }
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
struct TryBody {
    bot: i64,
    category: String,
    #[serde(default)]
    action: String,
    text: String,
}

/// The judgement as the 「試試看」 box shows it.
fn judgement_view(j: &Judgement, rules: &[GateRule]) -> Value {
    let rule_of = |id: Option<i64>| id.and_then(|i| rules.iter().find(|r| r.id == i)).map(view);
    let results: Vec<Value> = j
        .results
        .iter()
        .map(|(a, v)| {
            json!({
                "category": a.category, "action": a.action, "target": a.target,
                "outcome": v.outcome.name(), "rule": rule_of(v.rule),
            })
        })
        .collect();
    json!({
        "outcome": j.outcome.name(), "why": j.why.code(), "mode": j.mode.name(),
        "rule": rule_of(j.rule), "results": results, "unreadable": j.unreadable,
    })
}

async fn try_it(
    State(state): State<AppState>,
    Json(body): Json<TryBody>,
) -> Result<Json<Value>, ApiError> {
    check_bot(&state, body.bot).await?;
    if body.text.trim().is_empty() || body.text.chars().count() > 2000 {
        return Err(code("bad_target"));
    }
    let input = TryInput {
        category: body.category,
        action: body.action,
        text: body.text,
    };
    let j = state
        .gate()
        .try_input(body.bot, &input)
        .await
        .map_err(map)?;
    let rules = state.gate().rules_of(body.bot).await.map_err(map)?;
    Ok(Json(judgement_view(&j, &rules)))
}

#[derive(Deserialize)]
struct Edit {
    category: String,
    action: String,
    target: String,
    #[serde(default = "every_machine")]
    machine: String,
}

#[derive(Deserialize)]
struct AnswerBody {
    thread_id: i64,
    turn_id: i64,
    call_id: String,
    choice: String,
    #[serde(default)]
    rules: Vec<Edit>,
}

/// A button of an approval card. Allowed rules are checked before anything
/// happens, so a bad draft leaves the card open.
async fn answer(
    State(state): State<AppState>,
    Json(body): Json<AnswerBody>,
) -> Result<Json<Value>, ApiError> {
    let choice = Choice::parse(&body.choice).ok_or_else(|| code("bad_choice"))?;
    let edits: Vec<(String, String, String, String)> = body
        .rules
        .into_iter()
        .map(|e| (e.category, e.action, e.target.trim().to_owned(), e.machine))
        .collect();
    let sent = state
        .gate()
        .answer(body.thread_id, body.turn_id, &body.call_id, choice, &edits)
        .map_err(code)?;
    if !sent {
        return Err(ApiError::conflict("gate:not_waiting"));
    }
    Ok(Json(json!({ "ok": true })))
}

/// The Bots that are in allow-all mode now (the red bar across the site, FR-gate-3).
async fn open_bots(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let mut out = Vec::new();
    for bot in state.db().list_bots(false).await.map_err(map)? {
        let ctx = ViewCtx {
            bot: Some(bot.id),
            device: None,
        };
        let (mode, _) = state
            .db()
            .get_setting("bot.permission_mode", ctx)
            .await
            .map_err(map)?;
        if mode == "allow_all" {
            out.push(json!({ "id": bot.id, "name": bot.name }));
        }
    }
    Ok(Json(json!({ "bots": out })))
}

/// What the sandbox must keep closed for a Bot (read by #115).
async fn sandbox(
    State(state): State<AppState>,
    Query(q): Query<BotQuery>,
) -> Result<Json<Value>, ApiError> {
    check_bot(&state, q.bot).await?;
    let machine = q.machine.unwrap_or_else(|| "host".into());
    let rules = state
        .gate()
        .sandbox_rules(q.bot, &machine)
        .await
        .map_err(map)?;
    Ok(Json(rules.to_json()))
}

/// Whether commands run in a sandbox on this machine and which one (管理 › 系統
/// says 「這台沒有沙盒」 when not, FR-gate-19).
async fn sandbox_status(State(state): State<AppState>) -> Json<Value> {
    let e = state.engine();
    Json(json!({ "engine": e.code(), "available": e.available() }))
}

async fn capabilities(
    State(state): State<AppState>,
    Query(q): Query<BotQuery>,
) -> Result<Json<Value>, ApiError> {
    check_bot(&state, q.bot).await?;
    let caps: Vec<Value> = state
        .db()
        .gate_capabilities(q.bot)
        .await
        .map_err(map)?
        .into_iter()
        .map(|c| c.to_json())
        .collect();
    Ok(Json(json!({ "capabilities": caps })))
}

#[derive(Deserialize)]
struct CapabilityBody {
    bot: i64,
    capability: String,
    level: String,
}

async fn set_capability(
    State(state): State<AppState>,
    Extension(device): Extension<Device>,
    Json(body): Json<CapabilityBody>,
) -> Result<Json<Value>, ApiError> {
    check_bot(&state, body.bot).await?;
    let cap = CapabilityId::parse(&body.capability).ok_or_else(|| code("bad_capability"))?;
    let level = CapabilityLevel::parse(&body.level).ok_or_else(|| code("bad_capability"))?;
    let actor = format!("device:{}", device.id);
    let caps: Vec<Value> = state
        .db()
        .gate_apply_capability(body.bot, cap, level, &actor)
        .await
        .map_err(map)?
        .into_iter()
        .map(|c| c.to_json())
        .collect();
    Ok(Json(json!({ "capabilities": caps })))
}
