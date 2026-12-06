//! `/api/memory/probe`: the search test bench (FR-mem-33) — every chunk a sentence finds, with the score of each step — and how far search by meaning is.

use anybot_memory::now_ms;
use anybot_memory::search::{Ask, MIN_SCORE, search_all};
use anybot_memory::semantic::{Semantic, Status};
use axum::extract::State;
use axum::routing::post;
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::error::ApiError;
use crate::state::AppState;

/// Most chunks the bench lists.
const SHOWN: usize = 20;
/// Chunks the per-message search brings (FR-mem-18).
const BROUGHT: usize = 5;
/// Longest piece of a chunk shown, in characters.
const PREVIEW: usize = 120;

pub fn routes() -> Router<AppState> {
    Router::new().route("/memory/probe", post(probe))
}

/// Where search by meaning is, as the memory page shows it.
pub fn meaning_json(sem: &Semantic) -> Value {
    status_json(&sem.status())
}

/// One [`Status`] as the memory page reads it.
fn status_json(status: &Status) -> Value {
    match *status {
        Status::Waiting => json!({"state": "waiting"}),
        Status::Fetching { done, total } => {
            json!({"state": "fetching", "done": done, "total": total})
        }
        Status::Indexing { done, total } => {
            json!({"state": "indexing", "done": done, "total": total})
        }
        Status::Ready { chunks } => json!({"state": "ready", "done": chunks, "total": chunks}),
        Status::Failed => json!({"state": "failed"}),
    }
}

fn round(x: f64) -> f64 {
    (x * 1000.0).round() / 1000.0
}

#[derive(Deserialize)]
struct Probe {
    q: String,
    /// Search as this Bot sees the notes; without it, every note.
    bot: Option<i64>,
}

async fn probe(
    State(state): State<AppState>,
    Json(p): Json<Probe>,
) -> Result<Json<Value>, ApiError> {
    let q = p.q.trim();
    if q.is_empty() {
        return Err(ApiError::bad("probe_empty"));
    }
    let ask = Ask {
        bot: p.bot,
        limit: BROUGHT,
        now_ms: now_ms(),
    };
    let sem = state.meaning();
    let found = search_all(state.db(), Some(sem), q, ask)
        .await
        .map_err(|_| ApiError::internal())?;
    let mut kept = 0;
    let rows: Vec<Value> = found
        .iter()
        .take(SHOWN)
        .map(|f| {
            let counted = f.score >= MIN_SCORE && kept < BROUGHT;
            kept += usize::from(counted);
            let c = &f.hit.chunk;
            json!({
                "note_id": c.note_id, "chunk_id": c.id, "title": f.hit.title,
                "heading": c.heading, "text": c.body.chars().take(PREVIEW).collect::<String>(),
                "text_rank": f.why.text_rank, "coverage": round(f.why.coverage),
                "vec_rank": f.why.vec_rank, "similarity": round(f.why.similarity),
                "fused": round(f.why.fused), "via": f.why.via, "pinned": f.why.pinned,
                "recent": f.why.recent, "stale": f.why.stale, "score": round(f.score),
                "place": f.place, "brought": counted,
            })
        })
        .collect();
    Ok(Json(json!({
        "meaning": meaning_json(sem), "min_score": MIN_SCORE, "rows": rows,
    })))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    #[test]
    fn every_status_has_a_state_the_page_can_show() {
        assert_eq!(status_json(&Status::Waiting)["state"], "waiting");
        let f = status_json(&Status::Fetching { done: 1, total: 4 });
        assert_eq!(
            (f["state"].as_str(), f["done"].as_u64()),
            (Some("fetching"), Some(1))
        );
        let i = status_json(&Status::Indexing { done: 2, total: 9 });
        assert_eq!(
            (i["state"].as_str(), i["total"].as_u64()),
            (Some("indexing"), Some(9))
        );
        let r = status_json(&Status::Ready { chunks: 7 });
        assert_eq!(
            (r["done"].as_u64(), r["total"].as_u64()),
            (Some(7), Some(7))
        );
        assert_eq!(status_json(&Status::Failed)["state"], "failed");
    }

    use anybot_tools::test_support::WordsEmbedder;
    use axum::http::StatusCode;
    use serde_json::json;

    use crate::state::AppState;
    use crate::test_support::{Client, temp_db, vault_of};

    async fn client(name: &str) -> (Client, AppState) {
        let db = temp_db(name);
        let state = AppState::new(db.clone(), vault_of(&db))
            .with_embedder(Arc::new(WordsEmbedder::new("words")));
        let mut c = Client::with_state(db, state.clone());
        let r = c
            .post("/api/auth/setup", json!({"password": "longenough"}))
            .await;
        assert_eq!(r.status, StatusCode::OK);
        (c, state)
    }

    // FR-mem-33, FR-mem-32, FR-mem-10
    #[tokio::test]
    async fn the_bench_shows_every_step_and_a_note_its_nearest_by_meaning() {
        let (mut c, state) = client("memory_probe").await;
        let mut ids = Vec::new();
        for (title, body) in [
            ("王小明", "大學同學，手機 0912-345-678"),
            ("阿傑", "籃球朋友，聯絡用 LINE"),
            ("咖啡", "早上喝手沖"),
        ] {
            let r = c
                .post("/api/memory", json!({"title": title, "body": body}))
                .await;
            ids.push(r.json["id"].as_i64().unwrap());
        }
        let before = c.get("/api/memory").await;
        assert_eq!(before.json["stats"]["meaning"]["state"], "waiting");
        state.meaning().sync().await.unwrap();
        let after = c.get("/api/memory").await;
        assert_eq!(after.json["stats"]["meaning"]["state"], "ready");
        assert_eq!(after.json["stats"]["meaning"]["done"], 3);
        let r = c
            .post("/api/memory/probe", json!({"q": "王小明的電話"}))
            .await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.json);
        let first = &r.json["rows"][0];
        assert_eq!(first["title"], "王小明");
        assert_eq!(first["text_rank"], 1);
        assert!(first["vec_rank"].as_u64().is_some());
        assert!(first["similarity"].as_f64().unwrap() > 0.9);
        assert!(first["fused"].as_f64().unwrap() > 1.0);
        assert_eq!(first["brought"], true);
        // the shared meaning brings 阿傑 too, without a shared word
        let rows = r.json["rows"].as_array().unwrap();
        let jie = rows.iter().find(|x| x["title"] == "阿傑").unwrap();
        assert_eq!(jie["text_rank"], serde_json::Value::Null);
        let empty = c.post("/api/memory/probe", json!({"q": "  "})).await;
        assert_eq!(empty.status, StatusCode::BAD_REQUEST);
        let note = c.get(&format!("/api/memory/{}", ids[0])).await;
        assert_eq!(note.json["similar"][0]["title"], "阿傑");
        assert!(
            note.json["similar"]
                .as_array()
                .unwrap()
                .iter()
                .all(|s| s["title"] != "王小明")
        );
    }
}
