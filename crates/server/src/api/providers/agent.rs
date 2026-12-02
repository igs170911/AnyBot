//! External agents inside `/api/providers`: building the client, the test button.

use std::time::Duration;

use anybot_provider::{Acp, AcpPool, AgentSpec, ErrorKind, Failure, ProviderError};
use anybot_store::{Db, Provider};
use axum::Json;
use serde_json::{Value, json};

use super::timeouts_of;
use crate::error::ApiError;
use crate::state::AppState;

/// How long the test button waits for the agent's whole answer.
const TEST_LIMIT: Duration = Duration::from_secs(60);

/// A client for an external agent: its start command is the user's own or
/// the default of its kind; working folders live in `<data>/agents`.
pub(super) async fn client(db: &Db, pool: &AcpPool, p: &Provider) -> Result<Acp, ProviderError> {
    let kind = p.agent_kind.as_deref().and_then(anybot_core::agent_kind);
    let Some(kind) = kind else {
        return Err(ProviderError::new(ErrorKind::Unsupported));
    };
    let spec = AgentSpec {
        key: format!("p{}", p.id),
        name: kind.name.to_owned(),
        command: p.launch.clone().unwrap_or_else(|| kind.command.to_owned()),
        login: kind.login.to_owned(),
        kind: kind.id.to_owned(),
    };
    let dir = db
        .path()
        .parent()
        .map_or_else(|| "agents".into(), |d| d.join("agents"));
    let t = timeouts_of(db)
        .await
        .map_err(|_| ProviderError::new(ErrorKind::Other))?;
    Ok(Acp::new(spec, dir, pool.clone(), t))
}

fn answer(state: &str, agent: Option<&str>, message: &str) -> Value {
    json!({ "state": state, "level": "C", "agent": agent, "message": message })
}

/// Test button: start the agent, open a session and ask it to say ok. The
/// answer is `{state, level, agent, message}` where state is `missing`,
/// `login`, `ok` or `error`; the result is remembered with the services.
pub(super) async fn test(state: &AppState, p: &Provider) -> Result<Json<Value>, ApiError> {
    let acp = match client(state.db(), state.acp(), p).await {
        Ok(a) => a,
        Err(e) => return Ok(Json(answer("error", None, &e.message))),
    };
    let checked = tokio::time::timeout(TEST_LIMIT, acp.check(anybot_provider::CHECK_PROMPT)).await;
    let (out, models) = match checked {
        Ok(Ok(probe)) => {
            let mut models = vec![anybot_provider::DEFAULT_MODEL.to_owned()];
            models.extend(probe.models.into_iter().filter(|m| m != "default"));
            let out = answer(
                "ok",
                Some(&probe.agent),
                &anybot_core::coded("agent_test_ok", &[]),
            );
            (out, Some(models))
        }
        Ok(Err(f)) => (failed(&acp, f), None),
        Err(_) => (
            answer(
                "error",
                None,
                &anybot_core::coded("agent_no_answer_60", &[]),
            ),
            None,
        ),
    };
    let verdict = out["state"].as_str().unwrap_or("error");
    let message = out["message"].as_str().filter(|_| verdict != "ok");
    if let Some(m) = message {
        // The message carries the end of the agent's stderr when it died.
        eprintln!(
            "agent test failed: {}: {}",
            p.name,
            anybot_core::flat(&anybot_provider::scrub(m))
        );
    }
    state
        .db()
        .record_agent_test(p.id, verdict, message, models)
        .await?;
    Ok(Json(out))
}

fn failed(acp: &Acp, f: Failure) -> Value {
    let state = match f {
        Failure::Missing => "missing",
        Failure::Login => "login",
        Failure::Failed(_) => "error",
    };
    answer(state, None, &acp.error(f).message)
}
