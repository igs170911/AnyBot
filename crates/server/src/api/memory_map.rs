//! `/api/memory/map`: the memory map (FR-mem-35, 36, 38) — every note a point, the `[[links]]` as solid lines and the notes alike in meaning as dashed ones.

use std::collections::HashSet;

use anybot_store::MemFilter;
use axum::extract::{Query, State};
use axum::routing::get;
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::api::memory_probe::meaning_json;
use crate::error::ApiError;
use crate::state::AppState;

/// The weakest likeness sent; the page's slider picks a higher one without asking again.
const FLOOR: f32 = 0.3;

pub fn routes() -> Router<AppState> {
    Router::new().route("/memory/map", get(map))
}

#[derive(Deserialize)]
struct MapQuery {
    /// Only what this Bot sees; without it, every note.
    bot: Option<i64>,
}

async fn map(
    State(state): State<AppState>,
    Query(q): Query<MapQuery>,
) -> Result<Json<Value>, ApiError> {
    let db = state.db();
    let notes = db
        .memory_list(MemFilter {
            bot: q.bot,
            ..MemFilter::default()
        })
        .await?;
    let shown: HashSet<i64> = notes.iter().map(|n| n.id).collect();
    let nodes: Vec<Value> = notes
        .iter()
        .map(|n| {
            json!({
                "id": n.id, "title": n.title, "kind": n.kind, "scope": n.scope,
                "owner_bot": n.owner_bot, "chunks": n.chunks, "uses": n.uses,
                "created_ms": n.created_ms, "updated_ms": n.updated_ms,
            })
        })
        .collect();
    let links: Vec<Value> = db
        .memory_link_pairs()
        .await?
        .into_iter()
        .filter(|(a, b)| shown.contains(a) && shown.contains(b))
        .map(|(a, b)| json!([a, b]))
        .collect();
    let similar: Vec<Value> = state
        .meaning()
        .similar_pairs(FLOOR)
        .into_iter()
        .filter(|(a, b, _)| shown.contains(a) && shown.contains(b))
        .map(|(a, b, s)| json!([a, b, (f64::from(s) * 100.0).round() / 100.0]))
        .collect();
    Ok(Json(json!({
        "nodes": nodes, "links": links, "similar": similar,
        "meaning": meaning_json(state.meaning()),
    })))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use anybot_tools::test_support::WordsEmbedder;
    use axum::http::StatusCode;
    use serde_json::json;

    use crate::state::AppState;
    use crate::test_support::{Client, temp_db, vault_of};

    // FR-mem-35, FR-mem-36
    #[tokio::test]
    async fn the_map_has_points_solid_links_and_dashed_likeness() {
        let db = temp_db("memory_map");
        let state = AppState::new(db.clone(), vault_of(&db))
            .with_embedder(Arc::new(WordsEmbedder::new("words")));
        let mut c = Client::with_state(db, state.clone());
        c.post("/api/auth/setup", json!({"password": "longenough"}))
            .await;
        for (title, body) in [
            ("季度財報", "營收成長，見 [[年度預算]]"),
            ("年度預算", "預算 120 萬"),
            ("麻糬", "貓的疫苗"),
        ] {
            let r = c
                .post("/api/memory", json!({"title": title, "body": body}))
                .await;
            assert_eq!(r.status, StatusCode::OK);
        }
        let before = c.get("/api/memory/map").await;
        assert_eq!(before.json["nodes"].as_array().unwrap().len(), 3);
        assert_eq!(before.json["links"].as_array().unwrap().len(), 1);
        assert!(before.json["similar"].as_array().unwrap().is_empty());
        state.meaning().sync().await.unwrap();
        let after = c.get("/api/memory/map").await;
        let sim = after.json["similar"].as_array().unwrap();
        assert!(!sim.is_empty());
        assert!(sim.iter().all(|p| p[2].as_f64().unwrap() >= 0.3));
        let node = &after.json["nodes"][0];
        assert!(node["chunks"].as_i64().unwrap() >= 1);
        assert_eq!(after.json["meaning"]["state"], "ready");
        let other = c.get("/api/memory/map?bot=99").await;
        assert_eq!(other.status, StatusCode::OK);
    }
}
