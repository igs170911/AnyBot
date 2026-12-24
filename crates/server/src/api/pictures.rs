//! `GET /api/pictures/{id}`: a picture from a web page a Bot read, fetched by
//! this machine so the person's browser never talks to the other site.

use axum::Router;
use axum::extract::{Path, State};
use axum::http::{HeaderValue, header};
use axum::response::Response;
use axum::routing::get;

use crate::error::ApiError;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new().route("/pictures/{id}", get(one))
}

async fn one(State(state): State<AppState>, Path(id): Path<String>) -> Result<Response, ApiError> {
    let gone = || ApiError::missing("not_found_file");
    let kept = state.db().web_picture(&id).await?.ok_or_else(gone)?;
    let (data, kind) = state
        .watched_pages()
        .picture(&kept)
        .await
        .ok_or_else(gone)?;
    let mut res = super::files::serve(data, "picture", kind, false);
    res.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, max-age=604800, immutable"),
    );
    Ok(res)
}

#[cfg(test)]
mod tests {
    use anybot_store::WebPicture;
    use axum::http::StatusCode;
    use serde_json::json;

    use crate::test_support::{Client, temp_db};

    // INV-pic-1
    #[tokio::test]
    async fn only_a_kept_picture_on_the_public_web_is_answered_and_only_after_login() {
        let db = temp_db("pictures");
        let id = db
            .keep_web_picture(WebPicture {
                url: "http://127.0.0.1:9/a.png".into(),
                page: "http://127.0.0.1:9/".into(),
            })
            .await
            .unwrap();
        let mut c = Client::new(db);
        let path = format!("/api/pictures/{id}");
        assert_eq!(c.get(&path).await.status, StatusCode::UNAUTHORIZED);
        c.post("/api/auth/setup", json!({"password": "longenough"}))
            .await;
        // kept, but inside the network
        assert_eq!(c.get(&path).await.status, StatusCode::NOT_FOUND);
        let made_up = c
            .get("/api/pictures/https%3A%2F%2Fa.test%2F%3Fk%3Dsecret")
            .await;
        assert_eq!(made_up.status, StatusCode::NOT_FOUND);
    }
}
