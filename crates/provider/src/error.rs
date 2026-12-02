//! The seven kinds of failure, decided from structured facts only.

use serde::Serialize;

/// Why a call failed. Never decided by reading message text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorKind {
    /// Worth trying again shortly (rate limit, server hiccup, timeout).
    Temporary,
    /// Credit or plan limit used up; retrying will not help.
    QuotaExceeded,
    /// The key was missing, wrong or refused.
    AuthInvalid,
    /// Could not reach the service at all.
    Unreachable,
    /// The prompt does not fit the model.
    ContextTooLong,
    /// The service or model does not support what was asked.
    Unsupported,
    /// Anything else.
    Other,
}

impl ErrorKind {
    /// Kind for an HTTP status without a structured code.
    pub fn from_status(status: u16) -> Self {
        match status {
            401 | 403 => Self::AuthInvalid,
            402 => Self::QuotaExceeded,
            408 | 409 | 425 | 429 | 500..=599 if status != 501 => Self::Temporary,
            413 => Self::ContextTooLong,
            404 | 405 | 415 | 422 | 501 => Self::Unsupported,
            _ => Self::Other,
        }
    }

    /// Kind for the machine-readable `error.code` / `error.type` a service
    /// sends, if it is one we know.
    pub fn from_api_code(code: &str) -> Option<Self> {
        match code {
            "context_length_exceeded" | "string_above_max_length" => Some(Self::ContextTooLong),
            "insufficient_quota" | "billing_hard_limit_reached" | "billing_error" => {
                Some(Self::QuotaExceeded)
            }
            "invalid_api_key" | "authentication_error" | "permission_error" => {
                Some(Self::AuthInvalid)
            }
            "rate_limit_exceeded" | "server_error" | "overloaded_error" => Some(Self::Temporary),
            "model_not_found" | "unsupported_value" | "unsupported_parameter" => {
                Some(Self::Unsupported)
            }
            _ => None,
        }
    }

    /// Short message for the user.
    pub fn label(self) -> &'static str {
        match self {
            Self::Temporary => "服務暫時沒空，請稍後再試",
            Self::QuotaExceeded => "額度用完了",
            Self::AuthInvalid => "金鑰不對或沒有權限",
            Self::Unreachable => "連不上這個服務",
            Self::ContextTooLong => "內容太長，模型放不下",
            Self::Unsupported => "這個服務或模型不支援",
            Self::Other => "服務回了錯誤",
        }
    }

    /// Name used in logs, e.g. `quota_exceeded`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Temporary => "temporary",
            Self::QuotaExceeded => "quota_exceeded",
            Self::AuthInvalid => "auth_invalid",
            Self::Unreachable => "unreachable",
            Self::ContextTooLong => "context_too_long",
            Self::Unsupported => "unsupported",
            Self::Other => "other",
        }
    }
}

/// A failed call: the kind and a short message for the user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProviderError {
    /// What went wrong.
    pub kind: ErrorKind,
    /// Short Chinese message, with the HTTP status when there was one.
    pub message: String,
}

impl ProviderError {
    /// Error with the standard message for `kind`.
    pub fn new(kind: ErrorKind) -> Self {
        Self {
            kind,
            message: kind.label().to_owned(),
        }
    }

    /// Error that also names the HTTP status.
    pub fn http(kind: ErrorKind, status: u16) -> Self {
        Self {
            kind,
            message: format!("{}（HTTP {status}）", kind.label()),
        }
    }
}

/// A message made safe to write to a log: words that look like a key
/// (`sk-…`, or a long run of letters and digits) are replaced by `***`.
pub fn scrub(message: &str) -> String {
    let looks_secret = |w: &str| {
        let w = w.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '_');
        w.starts_with("sk-")
            || w.starts_with("key-")
            || (w.len() >= 24
                && w.chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
                && w.chars().any(|c| c.is_ascii_digit()))
    };
    message
        .split(' ')
        .map(|w| if looks_secret(w) { "***" } else { w })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scrub_hides_key_like_words() {
        let said = "Incorrect API key provided: sk-abc123def456. See docs";
        assert_eq!(scrub(said), "Incorrect API key provided: *** See docs");
        assert_eq!(scrub("Agent 沒回應：boom"), "Agent 沒回應：boom");
    }

    #[test]
    fn error_kind_from_status() {
        assert_eq!(ErrorKind::from_status(401), ErrorKind::AuthInvalid);
        assert_eq!(ErrorKind::from_status(403), ErrorKind::AuthInvalid);
        assert_eq!(ErrorKind::from_status(402), ErrorKind::QuotaExceeded);
        assert_eq!(ErrorKind::from_status(429), ErrorKind::Temporary);
        assert_eq!(ErrorKind::from_status(503), ErrorKind::Temporary);
        assert_eq!(ErrorKind::from_status(413), ErrorKind::ContextTooLong);
        assert_eq!(ErrorKind::from_status(404), ErrorKind::Unsupported);
        assert_eq!(ErrorKind::from_status(501), ErrorKind::Unsupported);
        assert_eq!(ErrorKind::from_status(400), ErrorKind::Other);
        assert_eq!(
            ErrorKind::from_api_code("insufficient_quota"),
            Some(ErrorKind::QuotaExceeded)
        );
        assert_eq!(ErrorKind::from_api_code("whatever"), None);
    }
}
