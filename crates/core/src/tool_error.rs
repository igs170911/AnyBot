//! Structured classification of tool failures (`INV-err-1`), used for event
//! observability (`tool.finished.error_kind`) and targeted loop self-recovery.

use crate::rules::words::{
    ERR_INVALID_ARGS_ZH, ERR_NOT_FOUND_ZH, ERR_PERMISSION_ZH, ERR_STALE_ZH, ERR_TRANSIENT_ZH,
};

/// Canonical category of why a tool call failed or was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ToolErrorKind {
    /// Blocked by the permission gate, sandbox, OS permissions, or policy.
    PermissionDenied,
    /// Malformed JSON, multiple JSON objects, missing required field, or schema mismatch.
    InvalidArgs,
    /// Target tool, file, element, Bot, machine, or URL resource does not exist.
    NotFound,
    /// Screen, element id, file contents, or revision changed since last read.
    StaleState,
    /// Temporary timeout, network blip, rate limit, or upstream 5xx.
    Transient,
    /// General non-zero exit code or uncategorized execution error.
    ExecutionFailed,
}

impl ToolErrorKind {
    /// Stable snake_case identifier written to `tool.finished.error_kind`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::PermissionDenied => "permission_denied",
            Self::InvalidArgs => "invalid_args",
            Self::NotFound => "not_found",
            Self::StaleState => "stale_state",
            Self::Transient => "transient",
            Self::ExecutionFailed => "execution_failed",
        }
    }

    /// Parse back from the snake_case wire representation.
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "permission_denied" => Some(Self::PermissionDenied),
            "invalid_args" => Some(Self::InvalidArgs),
            "not_found" => Some(Self::NotFound),
            "stale_state" => Some(Self::StaleState),
            "transient" => Some(Self::Transient),
            "execution_failed" => Some(Self::ExecutionFailed),
            _ => None,
        }
    }

    /// Whether retrying without changing approach may reasonably succeed.
    #[must_use]
    pub const fn retryable(self) -> bool {
        matches!(self, Self::Transient)
    }
}

const INVALID_ARGS_EN: &[&str] = &[
    "\"invalid_arguments\"",
    "\"several_json_objects\"",
    "invalid arguments",
    "missing required",
    "invalid json",
    "expected integer",
    "expected string",
    "expected boolean",
    "expected object",
    "expected array",
];

const STALE_EN: &[&str] = &[
    "stale",
    "screen changed",
    "revision conflict",
    "version conflict",
    "conflict (409)",
    "http 409",
    "not unique",
    "old_string not found",
    "file modified",
    "changed since",
];

const PERMISSION_EN: &[&str] = &[
    "permission denied",
    "access denied",
    "access is denied",
    "operation not permitted",
    "forbidden",
    "eacces",
    "eperm",
    "read-only file system",
    "unauthorized",
    "http 401",
    "http 403",
];

const TRANSIENT_EN: &[&str] = &[
    "timed out",
    "timeout",
    "deadline exceeded",
    "connection refused",
    "connection reset",
    "broken pipe",
    "temporarily unavailable",
    "resource busy",
    "database is locked",
    "rate limit",
    "too many requests",
    "http 429",
    "http 502",
    "http 503",
    "http 504",
    "bad gateway",
    "service unavailable",
    "gateway timeout",
];

const NOT_FOUND_EN: &[&str] = &[
    "no such file",
    "not found",
    "enoent",
    "does not exist",
    "unknown tool",
    "no such tool",
    "command not found",
    "http 404",
];

fn has_any(haystack: &str, needles: &[&str]) -> bool {
    needles.iter().any(|n| haystack.contains(n))
}

/// Deterministically classify a non-success tool outcome and its message (`INV-err-1`).
///
/// Priority order prevents ambiguous messages from drifting:
/// 1. Explicit gate denial (`outcome == "denied"`) -> `PermissionDenied`
/// 2. Structured schema/JSON errors -> `InvalidArgs`
/// 3. State/revision drift -> `StaleState`
/// 4. Permission/policy denial phrases -> `PermissionDenied`
/// 5. Transient network/timeout/rate-limit phrases -> `Transient`
/// 6. Missing resource phrases -> `NotFound`
/// 7. Fallback -> `ExecutionFailed`
#[must_use]
pub fn classify(outcome: &str, text: &str) -> ToolErrorKind {
    if outcome == "denied" {
        return ToolErrorKind::PermissionDenied;
    }
    let lower = text.to_ascii_lowercase();
    if has_any(&lower, INVALID_ARGS_EN) || has_any(text, ERR_INVALID_ARGS_ZH) {
        return ToolErrorKind::InvalidArgs;
    }
    if has_any(&lower, STALE_EN) || has_any(text, ERR_STALE_ZH) {
        return ToolErrorKind::StaleState;
    }
    if has_any(&lower, PERMISSION_EN) || has_any(text, ERR_PERMISSION_ZH) {
        return ToolErrorKind::PermissionDenied;
    }
    if has_any(&lower, TRANSIENT_EN) || has_any(text, ERR_TRANSIENT_ZH) {
        return ToolErrorKind::Transient;
    }
    if has_any(&lower, NOT_FOUND_EN) || has_any(text, ERR_NOT_FOUND_ZH) {
        return ToolErrorKind::NotFound;
    }
    ToolErrorKind::ExecutionFailed
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::{ToolErrorKind, classify};

    const ALL: [ToolErrorKind; 6] = [
        ToolErrorKind::PermissionDenied,
        ToolErrorKind::InvalidArgs,
        ToolErrorKind::NotFound,
        ToolErrorKind::StaleState,
        ToolErrorKind::Transient,
        ToolErrorKind::ExecutionFailed,
    ];

    // INV-err-1
    #[test]
    fn all_kinds_round_trip_and_only_transient_is_retryable() {
        for kind in ALL {
            assert_eq!(ToolErrorKind::parse(kind.as_str()), Some(kind));
            assert_eq!(kind.retryable(), kind == ToolErrorKind::Transient);
        }
        assert_eq!(ToolErrorKind::parse("unknown_kind"), None);
    }

    // INV-err-1
    #[test]
    fn classifies_canonical_chinese_and_english_tool_errors() {
        assert_eq!(
            classify("denied", "anything at all"),
            ToolErrorKind::PermissionDenied
        );
        assert_eq!(
            classify(
                "failed",
                r#"{"error":"invalid_arguments","field":"limit","expected":"integer"}"#
            ),
            ToolErrorKind::InvalidArgs
        );
        assert_eq!(
            classify("failed", r#"{"error":"several_json_objects","count":2}"#),
            ToolErrorKind::InvalidArgs
        );
        assert_eq!(
            classify("failed", "參數不是合法的 JSON，請重新呼叫"),
            ToolErrorKind::InvalidArgs
        );
        assert_eq!(
            classify("failed", "畫面變了，請先重新 screenshot"),
            ToolErrorKind::StaleState
        );
        assert_eq!(
            classify("failed", "old_string not found in file"),
            ToolErrorKind::StaleState
        );
        assert_eq!(
            classify("failed", "Permission denied (os error 13)"),
            ToolErrorKind::PermissionDenied
        );
        assert_eq!(
            classify("failed", "request timed out after 30s"),
            ToolErrorKind::Transient
        );
        assert_eq!(
            classify("failed", "連線逾時，請稍後再試"),
            ToolErrorKind::Transient
        );
        assert_eq!(
            classify("failed", "No such file or directory: foo.txt"),
            ToolErrorKind::NotFound
        );
        assert_eq!(
            classify("failed", "沒有這個工具：ghost"),
            ToolErrorKind::NotFound
        );
        assert_eq!(
            classify("failed", "exit code 1: assertion failed"),
            ToolErrorKind::ExecutionFailed
        );
    }

    proptest! {
        // INV-err-1
        #[test]
        fn classify_is_deterministic_never_panics_and_honors_hard_rules(
            outcome in ".*",
            text in ".*"
        ) {
            let a = classify(&outcome, &text);
            let b = classify(&outcome, &text);
            prop_assert_eq!(a, b);
            prop_assert_eq!(ToolErrorKind::parse(a.as_str()), Some(a));
            prop_assert_eq!(classify("denied", &text), ToolErrorKind::PermissionDenied);
            let schema_err = format!(r#"{{"error":"invalid_arguments","msg":{text:?}}}"#);
            prop_assert_eq!(classify("failed", &schema_err), ToolErrorKind::InvalidArgs);
        }
    }
}
