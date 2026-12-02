//! Stopping a Bot: every turn of every conversation and every background command (FR-bot-10).

use axum::Json;
use axum::extract::{Path, State};
use serde_json::{Value, json};

use super::{map_error, not_found};
use crate::error::ApiError;
use crate::state::AppState;

/// What was stopped.
pub(super) struct Stopped {
    pub turns: usize,
    pub commands: usize,
}

/// Stop the running turns and queued messages of all the Bot's conversations
/// and end its background commands. Conversations and files stay.
pub(super) async fn stop_bot(state: &AppState, id: i64) -> Result<Stopped, ApiError> {
    let threads = state.db().bot_thread_ids(id).await.map_err(map_error)?;
    let turns = threads
        .into_iter()
        .filter(|t| state.agent().stop(*t))
        .count();
    Ok(Stopped {
        turns,
        commands: state.files().stop_all_background(id),
    })
}

/// `POST /api/bots/{id}/stop`.
pub(super) async fn stop(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    if state.db().get_bot(id).await.map_err(map_error)?.is_none() {
        return Err(not_found());
    }
    let s = stop_bot(&state, id).await?;
    Ok(Json(json!({ "turns": s.turns, "commands": s.commands })))
}

#[cfg(test)]
mod tests {
    use axum::http::{Method, StatusCode};
    use serde_json::json;

    use crate::test_support::Client;

    async fn login(name: &str) -> Client {
        let mut c = Client::fresh(name);
        c.post("/api/auth/setup", json!({"password": "longenough"}))
            .await;
        c
    }

    // FR-bot-10
    #[tokio::test]
    async fn stopping_an_idle_bot_stops_nothing_and_a_missing_bot_is_404() {
        let mut c = login("bot_stop_idle").await;
        let id = c.post("/api/bots", json!({"name": "停"})).await.json["id"]
            .as_i64()
            .unwrap();
        let r = c.post(&format!("/api/bots/{id}/stop"), json!({})).await;
        assert_eq!(r.status, StatusCode::OK);
        assert_eq!(r.json, json!({"turns": 0, "commands": 0}));
        let r = c.post("/api/bots/999/stop", json!({})).await;
        assert_eq!(r.status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn the_bot_says_how_many_conversations_a_delete_takes_along() {
        let mut c = login("bot_stop_count").await;
        let id = c.post("/api/bots", json!({"name": "數"})).await.json["id"]
            .as_i64()
            .unwrap();
        assert_eq!(c.get(&format!("/api/bots/{id}")).await.json["threads"], 0);
        c.get(&format!("/api/bots/{id}/thread")).await;
        assert_eq!(c.get(&format!("/api/bots/{id}")).await.json["threads"], 1);
        let r = c
            .send(Method::DELETE, &format!("/api/bots/{id}"), None, &[])
            .await;
        assert_eq!(r.status, StatusCode::OK);
        // restorable: the Bot and its conversations come back
        let back = c.post(&format!("/api/bots/{id}/restore"), json!({})).await;
        assert_eq!(back.json["threads"], 1);
    }
}
