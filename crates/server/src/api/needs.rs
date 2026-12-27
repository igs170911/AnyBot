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

/// What AnyBot brings itself: `install.sh` has no part in it. (Alpine's Node.js comes from its packages: the
/// published one does not run there.)
pub(crate) fn brings_itself(id: &str, manager: &str) -> bool {
    id == "screen_driver" || (id == "node" && manager != "apk")
}
/// One install at a time.
pub(crate) static BUSY: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/system/needs", get(list))
        .route("/system/needs/install", post(install))
        .route("/system/needs/chromium", post(chromium))
}

/// This computer's report, with the screen tool's driver as the screen tool finds it.
pub(crate) async fn report(state: &AppState) -> anybot_tools::needs::Report {
    let screen = state.screen().backend();
    let mut report = crate::screen_here::caps_now(state.engine().available(), screen.as_ref())
        .await
        .needs
        .unwrap_or_default();
    // a Chromium AnyBot downloaded into its own folder counts as the browser (#665)
    if state.browser().executable().is_some() {
        report.set("browser", anybot_tools::needs::State::Ok);
    }
    report
}

/// 管理 › 系統 › 這台電腦: every need, and whether 「安裝」 can ask for the password here.
async fn list(State(state): State<AppState>) -> Json<Value> {
    let probe = anybot_tools::needs::Probe::here(has_screen());
    Json(json!({
        "needs": report(&state).await,
        "ask_password": can_ask_password(&probe),
        "chromium_mb": state.browser().chromium_mb(),
    }))
}

/// 「下載 Chromium」: the download the question card offers, started from here.
async fn chromium(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let _one = BUSY.try_lock().map_err(|_| ApiError::clash("needs_busy"))?;
    if state.browser().chromium_mb().is_none() {
        return Err(ApiError::bad("chromium_unavailable"));
    }
    if let Err(e) = state.browser().install_chromium().await {
        return Err(ApiError::coded(
            axum::http::StatusCode::BAD_GATEWAY,
            "chromium_download_failed",
        )
        .with(&[("why", &e.to_string())]));
    }
    Ok(Json(json!({ "needs": report(&state).await })))
}

/// What 「安裝」 sends: this computer's password, for the system packages (used once, never kept).
#[derive(Default, serde::Deserialize)]
struct InstallBody {
    #[serde(default)]
    password: Option<String>,
}

/// Install what is missing: the screen tool's driver the way its retry does, the rest with `install.sh`; the
/// system packages it cannot install itself with `sudo` and the password typed on the page (a window on the
/// host's own screen may be one nobody sees: the seat's login while the person works remotely), or else
/// `needs_password` and the command to copy.
async fn install(
    State(state): State<AppState>,
    body: Option<Json<InstallBody>>,
) -> Result<Json<Value>, ApiError> {
    let password = body
        .and_then(|Json(b)| b.password)
        .filter(|p| !p.is_empty());
    let _one = BUSY.try_lock().map_err(|_| ApiError::clash("needs_busy"))?;
    let before = report(&state).await;
    let lacking = before.lacking();
    if lacking.contains(&"screen_driver") {
        let screen = state.screen().backend();
        let _ = screen.recheck().await;
    }
    let mut outcome = crate::needs_here::Outcome::default();
    let mut no_node = None;
    if lacking.contains(&"node") && brings_itself("node", &before.manager) {
        let home = std::env::home_dir().unwrap_or_default();
        no_node = crate::node_here::install(&home).await.err();
    }
    if lacking.iter().any(|id| !brings_itself(id, &before.manager)) {
        let probe = anybot_tools::needs::Probe::here(has_screen());
        let data = data_dir(state.db());
        let target = Target {
            probe: &probe,
            data: &data,
            ask_password: false,
            packages: true,
        };
        outcome = run_installer(&target).await;
    }
    let sudo = std::path::Path::new("sudo");
    if !outcome.finish_as_root(sudo, password.as_deref()).await {
        return Err(ApiError::bad("wrong_computer_password"));
    }
    outcome.failed = outcome.failed.or(no_node);
    let after = report(&state).await;
    Ok(Json(json!({
        "ok": outcome.failed.is_none() && after.lacking().is_empty(),
        "needs_password": outcome.root_line().is_some(),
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
        // the size of the download is told only where there is one to download
        assert_eq!(
            r.json["chromium_mb"].is_number(),
            anybot_browser::pin_for(std::env::consts::OS, std::env::consts::ARCH).is_some()
        );
    }

    // FR-set-33: two pages pressing 「安裝」 do not run two package managers at once
    #[tokio::test]
    async fn a_second_install_is_refused_while_one_runs() {
        let mut c = Client::fresh("needs-busy");
        c.post("/api/auth/setup", json!({"password": "longenough"}))
            .await;
        let _one = super::BUSY.lock().await;
        for what in ["install", "chromium"] {
            let url = format!("/api/system/needs/{what}");
            let r = c.post(&url, json!({})).await;
            assert_eq!(
                (r.status, r.json["code"].as_str()),
                (StatusCode::CONFLICT, Some("needs_busy"))
            );
        }
    }
}
