//! `/api/pages`: interactive standalone pages (canvas) and their version history.

use anybot_store::{Page, PageFilter, PageSummary, PageVersion, SavePage};
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::error::ApiError;
use crate::state::AppState;

/// Maximum HTML/widget size accepted for a page (512 KiB).
const MAX_CODE_BYTES: usize = 512 * 1024;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/pages", get(list).post(create))
        .route("/pages/{id}", get(one).put(update).delete(remove))
        .route("/pages/{id}/versions/{v}/restore", post(restore))
}

#[derive(Deserialize)]
struct ListQuery {
    bot: Option<i64>,
    thread: Option<i64>,
    q: Option<String>,
    limit: Option<i64>,
}

#[derive(Deserialize)]
struct CreateBody {
    id: Option<String>,
    title: String,
    #[serde(default)]
    summary: String,
    code: String,
    bot_id: Option<i64>,
    thread_id: Option<i64>,
}

#[derive(Deserialize)]
struct UpdateBody {
    title: Option<String>,
    summary: Option<String>,
    code: Option<String>,
    pinned: Option<bool>,
}

fn summary_json(p: &PageSummary) -> Value {
    json!({
        "id": p.id,
        "title": p.title,
        "summary": p.summary,
        "bot_id": p.bot_id,
        "thread_id": p.thread_id,
        "version": p.version,
        "pinned": p.pinned,
        "created_ms": p.created_ms,
        "updated_ms": p.updated_ms,
    })
}

fn page_json(p: &Page, versions: &[PageVersion]) -> Value {
    json!({
        "id": p.id,
        "title": p.title,
        "summary": p.summary,
        "code": p.code,
        "bot_id": p.bot_id,
        "thread_id": p.thread_id,
        "version": p.version,
        "pinned": p.pinned,
        "created_ms": p.created_ms,
        "updated_ms": p.updated_ms,
        "versions": versions.iter().map(|v| json!({
            "version": v.version,
            "title": v.title,
            "created_ms": v.created_ms,
        })).collect::<Vec<_>>(),
    })
}

async fn list(
    State(s): State<AppState>,
    Query(q): Query<ListQuery>,
) -> Result<Json<Value>, ApiError> {
    let items = s
        .db()
        .list_pages(PageFilter {
            bot_id: q.bot,
            thread_id: q.thread,
            query: q.q,
            limit: q.limit,
        })
        .await?;
    Ok(Json(json!({
        "pages": items.iter().map(summary_json).collect::<Vec<_>>(),
    })))
}

async fn create(
    State(s): State<AppState>,
    Json(body): Json<CreateBody>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    if body.title.trim().is_empty() {
        return Err(ApiError::bad("page_title_empty"));
    }
    if body.code.len() > MAX_CODE_BYTES {
        return Err(ApiError::bad("page_too_large"));
    }
    let page = s
        .db()
        .save_page(SavePage {
            id: body.id,
            title: body.title,
            summary: body.summary,
            code: body.code,
            bot_id: body.bot_id,
            thread_id: body.thread_id,
        })
        .await?;
    let versions = s.db().list_page_versions(&page.id).await?;
    Ok((StatusCode::CREATED, Json(page_json(&page, &versions))))
}

async fn one(State(s): State<AppState>, Path(id): Path<String>) -> Result<Json<Value>, ApiError> {
    let Some(page) = s.db().get_page(&id).await? else {
        return Err(ApiError::missing("page_not_found"));
    };
    let versions = s.db().list_page_versions(&page.id).await?;
    Ok(Json(page_json(&page, &versions)))
}

async fn update(
    State(s): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<UpdateBody>,
) -> Result<Json<Value>, ApiError> {
    let page = if let Some(code) = body.code {
        if code.len() > MAX_CODE_BYTES {
            return Err(ApiError::bad("page_too_large"));
        }
        let Some(prev) = s.db().get_page(&id).await? else {
            return Err(ApiError::missing("page_not_found"));
        };
        let saved = s
            .db()
            .save_page(SavePage {
                id: Some(id.clone()),
                title: body.title.unwrap_or(prev.title),
                summary: body.summary.unwrap_or(prev.summary),
                code,
                bot_id: prev.bot_id,
                thread_id: prev.thread_id,
            })
            .await?;
        if let Some(pin) = body.pinned {
            s.db()
                .update_page_meta(&id, None, Some(pin))
                .await?
                .unwrap_or(saved)
        } else {
            saved
        }
    } else {
        s.db()
            .update_page_meta(&id, body.title, body.pinned)
            .await?
            .ok_or_else(|| ApiError::missing("page_not_found"))?
    };
    let versions = s.db().list_page_versions(&page.id).await?;
    Ok(Json(page_json(&page, &versions)))
}

async fn remove(
    State(s): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    if !s.db().delete_page(&id).await? {
        return Err(ApiError::missing("page_not_found"));
    }
    Ok(Json(json!({ "ok": true })))
}

async fn restore(
    State(s): State<AppState>,
    Path((id, v)): Path<(String, i64)>,
) -> Result<Json<Value>, ApiError> {
    let Some(page) = s.db().restore_page_version(&id, v).await? else {
        return Err(ApiError::missing("page_not_found"));
    };
    let versions = s.db().list_page_versions(&page.id).await?;
    Ok(Json(page_json(&page, &versions)))
}

#[cfg(test)]
mod tests {
    use axum::http::{Method, StatusCode};
    use serde_json::json;

    use crate::test_support::Client;

    #[tokio::test]
    async fn pages_crud_and_version_restore_work_over_http() {
        let mut c = Client::fresh("api-pages");
        c.post("/api/auth/setup", json!({"password": "longenough"}))
            .await;

        let created = c
            .post(
                "/api/pages",
                json!({
                    "title": "Sales Dashboard",
                    "summary": "Monthly numbers",
                    "code": "<ab-card title=\"Sales\">v1</ab-card>"
                }),
            )
            .await;
        assert_eq!(created.status, StatusCode::CREATED);
        let id = created.json["id"].as_str().unwrap().to_string();
        assert_eq!(created.json["version"], 1);

        let updated = c
            .send(
                Method::PUT,
                &format!("/api/pages/{id}"),
                Some(json!({ "code": "<ab-card title=\"Sales\">v2</ab-card>", "pinned": true })),
                &[],
            )
            .await;
        assert_eq!(updated.status, StatusCode::OK);
        assert_eq!(updated.json["version"], 2);
        assert_eq!(updated.json["pinned"], true);
        assert_eq!(updated.json["versions"].as_array().unwrap().len(), 2);

        let restored = c
            .post(&format!("/api/pages/{id}/versions/1/restore"), json!({}))
            .await;
        assert_eq!(restored.status, StatusCode::OK);
        assert_eq!(restored.json["version"], 3);
        assert!(restored.json["code"].as_str().unwrap().contains("v1"));

        let listed = c.get("/api/pages?q=sales").await;
        assert_eq!(listed.status, StatusCode::OK);
        assert_eq!(listed.json["pages"].as_array().unwrap().len(), 1);

        let del = c
            .send(Method::DELETE, &format!("/api/pages/{id}"), None, &[])
            .await;
        assert_eq!(del.status, StatusCode::OK);
        assert_eq!(
            c.get(&format!("/api/pages/{id}")).await.status,
            StatusCode::NOT_FOUND
        );
    }

    // a page that is not there, or not a page, is refused and leaves the others as they were
    #[tokio::test]
    async fn a_page_without_a_name_too_large_or_not_there_is_refused() {
        let mut c = Client::fresh("pages_refused");
        c.post("/api/auth/setup", json!({"password": "longenough"}))
            .await;
        let large = "x".repeat(super::MAX_CODE_BYTES + 1);
        let page = |title: &str, code: &str| json!({ "title": title, "summary": "", "code": code });
        for (body, why) in [
            (page("  ", "a"), "page_title_empty"),
            (page("Big", &large), "page_too_large"),
        ] {
            let r = c.post("/api/pages", body).await;
            assert_eq!(
                (r.status, &r.json["code"]),
                (StatusCode::BAD_REQUEST, &json!(why))
            );
        }
        let made = c.post("/api/pages", page("One", "a")).await;
        let id = made.json["id"].as_str().unwrap().to_owned();
        let one = format!("/api/pages/{id}");
        let gone = "/api/pages/none";
        for (method, path, body, want) in [
            (
                Method::PUT,
                one.as_str(),
                json!({ "code": large }),
                StatusCode::BAD_REQUEST,
            ),
            (
                Method::PUT,
                gone,
                json!({ "code": "b" }),
                StatusCode::NOT_FOUND,
            ),
            (
                Method::PUT,
                gone,
                json!({ "title": "b" }),
                StatusCode::NOT_FOUND,
            ),
            (Method::DELETE, gone, json!(null), StatusCode::NOT_FOUND),
            (
                Method::POST,
                "/api/pages/none/versions/1/restore",
                json!({}),
                StatusCode::NOT_FOUND,
            ),
        ] {
            let r = c.send(method, path, Some(body), &[]).await;
            assert_eq!(r.status, want, "{path}");
        }
        // only the name changes: no new version
        let named = c
            .send(Method::PUT, &one, Some(json!({ "title": "Two" })), &[])
            .await;
        assert_eq!(
            (&named.json["title"], &named.json["version"]),
            (&json!("Two"), &json!(1))
        );
        let read = c.get(&one).await;
        assert_eq!(
            (&read.json["title"], &read.json["code"]),
            (&json!("Two"), &json!("a"))
        );
    }
}
