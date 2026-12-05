//! `/api/system/needs`: what this computer has of the list of what AnyBot
//! needs, and 「安裝」 for what is missing (FR-set-33, FR-set-34).

use axum::extract::State;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{Value, json};

use crate::error::ApiError;
use crate::hand::has_screen;
use crate::needs_here::{Target, can_ask_password, data_dir, install as run_installer};
use crate::state::AppState;

/// One install at a time.
static BUSY: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/system/needs", get(list))
        .route("/system/needs/install", post(install))
}

/// This computer's report, with the screen tool's driver as the screen tool finds it.
async fn report(state: &AppState) -> anybot_tools::needs::Report {
    let screen = state.screen().backend();
    crate::screen_here::caps_now(state.engine().available(), screen.as_ref())
        .await
        .needs
        .unwrap_or_default()
}

/// 管理 › 系統 › 這台電腦: every need, and whether 「安裝」 can ask for the password here.
async fn list(State(state): State<AppState>) -> Json<Value> {
    let probe = anybot_tools::needs::Probe::here(has_screen());
    Json(json!({
        "needs": report(&state).await,
        "ask_password": can_ask_password(&probe),
    }))
}

/// Install what is missing: the screen tool's driver the way its retry does,
/// the rest with `install.sh` (one password window, or a command to copy).
async fn install(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let _one = BUSY.try_lock().map_err(|_| ApiError::clash("needs_busy"))?;
    let before = report(&state).await;
    let lacking = before.lacking();
    if lacking.contains(&"screen_driver") {
        let screen = state.screen().backend();
        let _ = screen.recheck().await;
    }
    let mut outcome = crate::needs_here::Outcome::default();
    if lacking.iter().any(|id| *id != "screen_driver") {
        let probe = anybot_tools::needs::Probe::here(has_screen());
        let data = data_dir(state.db());
        let target = Target {
            probe: &probe,
            data: &data,
            ask_password: can_ask_password(&probe),
        };
        outcome = run_installer(&target).await;
    }
    let after = report(&state).await;
    Ok(Json(json!({
        "ok": outcome.failed.is_none() && after.lacking().is_empty(),
        "command": outcome.command,
        "failed": outcome.failed,
        "needs": after,
    })))
}

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;
    use serde_json::json;

    use crate::test_support::Client;

    // FR-set-34
    #[tokio::test]
    async fn the_card_reads_every_need_of_this_computer() {
        let mut c = Client::fresh("needs-list");
        c.post("/api/auth/setup", json!({"password": "longenough"}))
            .await;
        let r = c.get("/api/system/needs").await;
        assert_eq!(r.status, StatusCode::OK);
        let ids: Vec<&str> = r.json["needs"]["items"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|i| i["id"].as_str())
            .collect();
        assert!(
            ids.contains(&"browser") && ids.contains(&"python_libs"),
            "{ids:?}"
        );
        assert!(r.json["ask_password"].is_boolean());
    }
}
