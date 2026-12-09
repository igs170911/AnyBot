//! Small things about using a model in a turn: its thinking level, why it is given up on, how events name it,
//! how long a call took.

use std::time::Instant;

use anybot_core::coded;
use anybot_provider::{ErrorKind, Thinking};
use anybot_store::BotModel;
use serde_json::{Value, json};

pub(super) fn thinking_of(s: &str) -> Thinking {
    match s {
        "fast" => Thinking::Fast,
        "balanced" => Thinking::Balanced,
        "deep" => Thinking::Deep,
        _ => Thinking::Auto,
    }
}

/// Short reason shown when a model is given up on, if its failure allows a
/// switch.
pub(super) fn switch_reason(kind: ErrorKind) -> Option<String> {
    match kind {
        ErrorKind::AuthInvalid => Some(coded("reason_auth_invalid", &[])),
        ErrorKind::QuotaExceeded => Some(coded("reason_quota_exceeded", &[])),
        ErrorKind::Unreachable => Some(coded("reason_unreachable", &[])),
        ErrorKind::Temporary => Some(coded("reason_temporary", &[])),
        // the service has no such model (or refuses the request): another model of the Bot may do
        ErrorKind::Unsupported => Some(coded("reason_unsupported", &[])),
        _ => None,
    }
}

pub(super) fn ms(since: Instant) -> u64 {
    u64::try_from(since.elapsed().as_millis()).unwrap_or(u64::MAX)
}

pub(super) fn model_ref(m: &BotModel) -> Value {
    json!({ "provider_id": m.provider_id, "model": m.model })
}
