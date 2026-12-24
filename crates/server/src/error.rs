//! Errors returned by the JSON API: a `code` the web translates, plus the Chinese text.

use anybot_core::{Lang, render, render_coded};
use axum::Json;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde_json::json;

/// An error answered as `{"error": "...", "code": "...", "params": {...}}` with a status code.
/// `error` is the text in Chinese (for old clients and logs); the web translates `code`.
#[derive(Debug)]
pub struct ApiError {
    status: StatusCode,
    message: String,
    retry_after: Option<u64>,
    code: Option<String>,
    params: Vec<(String, String)>,
}

impl ApiError {
    pub fn new(status: StatusCode, message: impl Into<String>) -> Self {
        Self {
            status,
            message: message.into(),
            retry_after: None,
            code: None,
            params: Vec::new(),
        }
    }

    /// An error with a stable code; the text comes from the catalog (`err.<code>`).
    pub fn coded(status: StatusCode, code: &str) -> Self {
        let mut e = Self::new(status, render(Lang::ZhTw, &format!("err.{code}"), &[]));
        e.code = Some(code.to_owned());
        e
    }

    /// The text of the error, as it is written for the user.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// The text of the error in `lang`.
    pub(crate) fn message_in(&self, lang: Lang) -> String {
        let Some(code) = &self.code else {
            return self.message.clone();
        };
        let written: Vec<(&str, String)> = self
            .params
            .iter()
            .map(|(k, v)| (k.as_str(), render_coded(lang, v)))
            .collect();
        let refs: Vec<(&str, &str)> = written.iter().map(|(k, v)| (*k, v.as_str())).collect();
        render(lang, &format!("err.{code}"), &refs)
    }

    /// 400 with a code.
    pub fn bad(code: &str) -> Self {
        Self::coded(StatusCode::BAD_REQUEST, code)
    }

    /// 409 with a code.
    pub fn clash(code: &str) -> Self {
        Self::coded(StatusCode::CONFLICT, code)
    }

    /// 404 with a code.
    pub fn missing(code: &str) -> Self {
        Self::coded(StatusCode::NOT_FOUND, code)
    }

    /// Fill `{name}` parameters in the text and hand them to the web as well.
    pub fn with(mut self, params: &[(&str, &str)]) -> Self {
        if let Some(code) = &self.code {
            // a parameter may itself be a coded string: the text writes it out
            let flat: Vec<(String, String)> = params
                .iter()
                .map(|(k, v)| ((*k).to_owned(), render_coded(Lang::ZhTw, v)))
                .collect();
            let refs: Vec<(&str, &str)> =
                flat.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
            self.message = render(Lang::ZhTw, &format!("err.{code}"), &refs);
        }
        self.params = params
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect();
        self
    }

    /// The stable code of the error (`internal` when it has none), for a page that translates it.
    pub fn code(&self) -> &str {
        self.code.as_deref().unwrap_or("internal")
    }

    pub fn bad_request(message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, message)
    }

    pub fn unauthorized() -> Self {
        Self::coded(StatusCode::UNAUTHORIZED, "unauthorized")
    }

    pub fn conflict(message: impl Into<String>) -> Self {
        Self::new(StatusCode::CONFLICT, message)
    }

    pub fn internal() -> Self {
        Self::coded(StatusCode::INTERNAL_SERVER_ERROR, "internal")
    }

    /// 429 telling the client how many seconds to wait.
    pub fn locked(seconds: u64) -> Self {
        let mut e = Self::coded(StatusCode::TOO_MANY_REQUESTS, "locked")
            .with(&[("seconds", &seconds.to_string())]);
        e.retry_after = Some(seconds);
        e
    }
}

impl From<anybot_store::Error> for ApiError {
    fn from(e: anybot_store::Error) -> Self {
        eprintln!("database error: {e}");
        match e {
            // These explain what the user must fix and never contain a secret.
            anybot_store::Error::MasterKey(ref text) => {
                Self::from_coded(StatusCode::INTERNAL_SERVER_ERROR, text)
            }
            anybot_store::Error::SecretUnreadable(id) => {
                Self::coded(StatusCode::INTERNAL_SERVER_ERROR, "secret_unreadable")
                    .with(&[("id", &id.to_string())])
            }
            anybot_store::Error::BadSecret(ref text) | anybot_store::Error::Skill(ref text) => {
                Self::from_coded(StatusCode::BAD_REQUEST, text)
            }
            anybot_store::Error::Setting(ref se) => {
                let (code, params) = se.parts();
                let refs: Vec<(&str, &str)> =
                    params.iter().map(|(k, v)| (*k, v.as_str())).collect();
                Self::bad(code).with(&refs)
            }
            anybot_store::Error::SecretInUse(ref text) => {
                Self::from_coded(StatusCode::CONFLICT, text)
            }
            ref other => Self::from_store_code(other).unwrap_or_else(Self::internal),
        }
    }
}

impl ApiError {
    /// An error from a coded string (`anybot_core::coded`); other text is sent as it is.
    pub fn from_coded(status: StatusCode, text: &str) -> Self {
        match anybot_core::decode(text) {
            Some((code, params)) => {
                let refs: Vec<(&str, &str)> = params
                    .iter()
                    .map(|(k, v)| (k.as_str(), v.as_str()))
                    .collect();
                Self::coded(status, &code).with(&refs)
            }
            None => Self::new(status, text),
        }
    }

    /// The error for a refused face.
    pub fn face(e: &anybot_core::FaceError) -> Self {
        Self::bad(&e.code())
    }

    /// The coded API error for a store error the user can fix, if it is one.
    fn from_store_code(e: &anybot_store::Error) -> Option<Self> {
        use anybot_store::Error as E;
        let (status, code, params): (StatusCode, &'static str, Vec<(&str, String)>) = match e {
            E::NoSuchSecret(_) => (StatusCode::NOT_FOUND, "not_found_secret", vec![]),
            E::NoSuchBot(_) => (StatusCode::NOT_FOUND, "not_found_bot", vec![]),
            E::NoSuchGroup(_) => (StatusCode::NOT_FOUND, "not_found_group", vec![]),
            E::NoSuchProvider(id) => (
                StatusCode::BAD_REQUEST,
                "no_such_provider",
                vec![("id", id.to_string())],
            ),
            E::BotNameTaken(n) => (
                StatusCode::CONFLICT,
                "bot_name_taken",
                vec![("name", n.clone())],
            ),
            E::TooManyModels => (StatusCode::BAD_REQUEST, "too_many_models", vec![]),
            E::ProviderInUse(bots) => (
                StatusCode::CONFLICT,
                "provider_in_use",
                vec![("bots", bots.join("、"))],
            ),
            E::BadPack(code) | E::BadBotText(code) | E::BadBackup(code) => {
                (StatusCode::BAD_REQUEST, code, vec![])
            }
            E::BadTitle => (StatusCode::BAD_REQUEST, "bad_title", vec![]),
            E::BadGroupName => (StatusCode::BAD_REQUEST, "bad_group_name", vec![]),
            E::GroupNameTaken => (StatusCode::CONFLICT, "group_name_taken", vec![]),
            E::GroupTooSmall => (StatusCode::BAD_REQUEST, "group_too_small", vec![]),
            E::BadMembers => (StatusCode::BAD_REQUEST, "bad_members", vec![]),
            E::McpNameTaken(n) => (
                StatusCode::CONFLICT,
                "mcp_name_taken",
                vec![("name", n.clone())],
            ),
            E::DiskFull => (StatusCode::SERVICE_UNAVAILABLE, "disk_full", vec![]),
            E::BadAttachment => (StatusCode::BAD_REQUEST, "attachment_id_bad", vec![]),
            E::BadTarget(d) => (
                StatusCode::BAD_REQUEST,
                "bad_target",
                vec![("detail", d.clone())],
            ),
            _ => return None,
        };
        let refs: Vec<(&str, &str)> = params.iter().map(|(k, v)| (*k, v.as_str())).collect();
        Some(Self::coded(status, code).with(&refs))
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let mut body = json!({ "error": self.message });
        if let (Some(code), Some(map)) = (self.code, body.as_object_mut()) {
            map.insert("code".into(), json!(code));
            let params: serde_json::Map<String, serde_json::Value> = self
                .params
                .iter()
                .map(|(k, v)| (k.clone(), json!(v)))
                .collect();
            map.insert("params".into(), json!(params));
        }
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

#[cfg(test)]
#[path = "error_tests.rs"]
mod tests;
