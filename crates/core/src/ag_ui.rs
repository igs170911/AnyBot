//! AG-UI protocol compatibility adapter (M5 U-7).
//!
//! Maps AnyBot's canonical turn events to AG-UI typed events without rewriting
//! AnyBot's native SSE stream or disguising failures/interruptions as success.

use serde_json::{Value, json};

/// Supported AG-UI protocol event subset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgUiEvent {
    pub event_type: &'static str,
    pub payload: Value,
}

/// Map one AnyBot turn event `(kind, body)` to an AG-UI event, if applicable (INV-agui-1).
///
/// Failures, interruptions, stops, and blocks are never mapped to `RUN_FINISHED`.
#[must_use]
pub fn map_event(run_id: &str, thread_id: i64, kind: &str, body: &Value) -> Option<AgUiEvent> {
    match kind {
        "turn.started" => Some(AgUiEvent {
            event_type: "RUN_STARTED",
            payload: json!({
                "threadId": thread_id.to_string(),
                "runId": run_id,
            }),
        }),
        "text.delta" => Some(AgUiEvent {
            event_type: "TEXT_MESSAGE_CONTENT",
            payload: json!({
                "runId": run_id,
                "delta": body.get("text").and_then(Value::as_str).unwrap_or_default(),
            }),
        }),
        "tool.call" => Some(AgUiEvent {
            event_type: "TOOL_CALL_START",
            payload: json!({
                "runId": run_id,
                "toolCallId": body.get("id").and_then(Value::as_str).unwrap_or_default(),
                "toolCallName": body.get("name").and_then(Value::as_str).unwrap_or_default(),
            }),
        }),
        "tool.finished" => Some(AgUiEvent {
            event_type: "TOOL_CALL_RESULT",
            payload: json!({
                "runId": run_id,
                "toolCallId": body.get("id").and_then(Value::as_str).unwrap_or_default(),
                "outcome": body.get("outcome").and_then(Value::as_str).unwrap_or("unknown"),
            }),
        }),
        "ui.surface.created" | "ui.surface.updated" => Some(AgUiEvent {
            event_type: "CUSTOM",
            payload: json!({
                "name": format!("anybot.{kind}"),
                "runId": run_id,
                "value": body,
            }),
        }),
        "turn.ended" => {
            let reason = body
                .get("reason")
                .and_then(Value::as_str)
                .unwrap_or("failed");
            if reason == "done" {
                Some(AgUiEvent {
                    event_type: "RUN_FINISHED",
                    payload: json!({
                        "threadId": thread_id.to_string(),
                        "runId": run_id,
                    }),
                })
            } else {
                Some(AgUiEvent {
                    event_type: "RUN_ERROR",
                    payload: json!({
                        "threadId": thread_id.to_string(),
                        "runId": run_id,
                        "code": reason,
                    }),
                })
            }
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;
    use serde_json::json;

    use super::map_event;

    // INV-agui-1
    proptest! {
        #[test]
        fn non_done_turn_end_is_never_disguised_as_run_finished(
            reason in prop_oneof![
                Just("failed"),
                Just("interrupted"),
                Just("stopped"),
                Just("blocked"),
                Just("paused"),
                Just("unknown"),
            ]
        ) {
            let ev = map_event("r1", 7, "turn.ended", &json!({ "reason": reason })).unwrap();
            prop_assert_eq!(ev.event_type, "RUN_ERROR");
            prop_assert_eq!(ev.payload["code"].as_str(), Some(reason));
        }
    }

    #[test]
    fn done_turn_and_tool_events_map_cleanly() {
        let start = map_event("r1", 7, "turn.started", &json!({})).unwrap();
        assert_eq!(start.event_type, "RUN_STARTED");
        let tool = map_event("r1", 7, "tool.call", &json!({ "id": "c1", "name": "read" })).unwrap();
        assert_eq!(tool.event_type, "TOOL_CALL_START");
        let end = map_event("r1", 7, "turn.ended", &json!({ "reason": "done" })).unwrap();
        assert_eq!(end.event_type, "RUN_FINISHED");
    }
}
