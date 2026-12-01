use axum::http::StatusCode;

use super::Client;

#[tokio::test]
async fn index_html_is_served() {
    let mut c = Client::fresh("static");
    let r = c.get("/").await;
    assert_eq!(r.status, StatusCode::OK);
}

#[tokio::test]
async fn unknown_path_is_404() {
    let mut c = Client::fresh("static404");
    assert_eq!(c.get("/nope.js").await.status, StatusCode::NOT_FOUND);
}
