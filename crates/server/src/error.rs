//! Errors returned by the JSON API.

use axum::Json;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde_json::json;

/// An error answered as `{"error": "..."}` with a status code.
#[derive(Debug)]
pub struct ApiError {
    status: StatusCode,
    message: String,
    retry_after: Option<u64>,
}

impl ApiError {
    pub fn new(status: StatusCode, message: impl Into<String>) -> Self {
        Self {
            status,
            message: message.into(),
            retry_after: None,
        }
    }

    pub fn bad_request(message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, message)
    }

    pub fn unauthorized() -> Self {
        Self::new(StatusCode::UNAUTHORIZED, "請先登入")
    }

    pub fn conflict(message: impl Into<String>) -> Self {
        Self::new(StatusCode::CONFLICT, message)
    }

    pub fn internal() -> Self {
        Self::new(StatusCode::INTERNAL_SERVER_ERROR, "伺服器發生錯誤")
    }

    /// 429 telling the client how many seconds to wait.
    pub fn locked(seconds: u64) -> Self {
        Self {
            status: StatusCode::TOO_MANY_REQUESTS,
            message: format!("錯誤次數太多，請 {seconds} 秒後再試"),
            retry_after: Some(seconds),
        }
    }
}

impl From<anybot_store::Error> for ApiError {
    fn from(e: anybot_store::Error) -> Self {
        eprintln!("資料庫錯誤：{e}");
        match e {
            // These explain what the user must fix and never contain a secret.
            anybot_store::Error::MasterKey(_) | anybot_store::Error::SecretUnreadable(_) => {
                Self::new(StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
            }
            anybot_store::Error::BadSecret(_) => Self::bad_request(e.to_string()),
            anybot_store::Error::NoSuchSecret(_) => Self::new(StatusCode::NOT_FOUND, e.to_string()),
            anybot_store::Error::SecretInUse(_) => Self::conflict(e.to_string()),
            anybot_store::Error::ProviderInUse(_) => Self::new(StatusCode::CONFLICT, e.to_string()),
            _ => Self::internal(),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let mut body = json!({ "error": self.message });
        if let (Some(secs), Some(map)) = (self.retry_after, body.as_object_mut()) {
            map.insert("retry_after_secs".into(), json!(secs));
        }
        let mut res = (self.status, Json(body)).into_response();
        if let Some(secs) = self.retry_after
            && let Ok(v) = HeaderValue::from_str(&secs.to_string())
        {
            res.headers_mut().insert(header::RETRY_AFTER, v);
        }
        res
    }
}
