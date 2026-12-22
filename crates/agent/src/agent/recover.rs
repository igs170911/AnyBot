//! Closing a turn left open when the server stopped in the middle of it.

use anybot_store::{Event, Thread};
use serde_json::{Value, json};

use super::Agent;
use crate::error::Result;

/// Why a turn has no end: the server stopped in the middle of it.
const RESTART: &str = "restart_interrupted";

impl Agent {
    /// Close a turn that has no end because the server stopped. The caller
    /// holds the thread's lock and no runner is active.
    pub(crate) async fn recover(&self, thread: &Thread) -> Result<()> {
        self.close_open(thread, RESTART).await
    }

    /// Close the newest turn if it has no end, saying why with the message `code`: after a
    /// restart, or when the turn itself broke (a write that failed) and so never stored its end.
    pub(crate) async fn close_open(&self, thread: &Thread, code: &str) -> Result<()> {
        let starts = self
            .db()
            .thread_events_of_kind(thread.id, "turn.started", 0, u64::MAX)
            .await?;
        let Some(started) = starts.last() else {
            return Ok(());
        };
        let ends = self
            .db()
            .thread_events_of_kind(thread.id, "turn.ended", started.seq, u64::MAX)
            .await?;
        if !ends.is_empty() {
            return Ok(());
        }
        let Some(turn) = started.data.turn_id else {
            return Ok(());
        };
        let partial: String = self
            .db()
            .turn_deltas(thread.id, turn, u64::MAX)
            .await?
            .iter()
            .filter_map(|e| serde_json::from_str::<Value>(&e.data.body).ok())
            .filter_map(|v| v.get("text").and_then(Value::as_str).map(str::to_owned))
            .collect();
        if !partial.is_empty() {
            self.note(
                thread,
                turn,
                "text.done",
                json!({ "text": partial, "interrupted": true }),
            )
            .await?;
        }
        let steps = self
            .db()
            .thread_range(thread.id, started.seq, u64::MAX)
            .await?
            .into_iter()
            .filter(|e| e.data.turn_id == Some(turn))
            .collect::<Vec<_>>();
        let resume = unfinished_tools(&steps);
        // a restart is no failure of the turn, however early it came; one that broke by itself before its first
        // step would only break again
        let can_go_on = code == RESTART || steps.iter().any(|e| e.data.kind == "step.model");
        let body = json!({
            "reason": if can_go_on { "interrupted" } else { "failed" },
            "error_kind": "interrupted",
            "message": anybot_core::coded(code, &[]),
            "resume": resume,
            "usage": {},
        });
        if anybot_store::should_drop_on_turn_end(self.db().temp_keep_hours().await)
            && let Err(e) = self.db().sweep_thread_temp_files(thread.id).await
        {
            eprintln!("cleaning interrupted turn screenshots failed: {e}");
        }
        self.note(thread, turn, "turn.ended", body).await?;
        self.note_interrupted(thread).await
    }
}

/// The tools of a turn that were asked for but did not finish: whether each
/// may have run (it had started) or did not run at all, together with its
/// deterministic `op_state` and `recovery` action (R-D).
fn unfinished_tools(events: &[Event]) -> Vec<Value> {
    use anybot_core::op_state::{OpState, RecoveryAction, recovery_action};

    let body = |e: &Event| serde_json::from_str::<Value>(&e.data.body).unwrap_or(Value::Null);
    let id = |e: &Event| {
        body(e)
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    let has = |kind: &str, want: &str| events.iter().any(|e| e.data.kind == kind && id(e) == want);
    events
        .iter()
        .filter(|e| e.data.kind == "tool.call")
        .filter(|e| !has("tool.finished", &id(e)))
        .map(|e| {
            let started = has("tool.started", &id(e));
            let state = if started { "maybe" } else { "not_run" };
            let op_state = if started {
                OpState::Unknown
            } else {
                OpState::Requested
            };
            let recovery = match recovery_action(op_state, true) {
                RecoveryAction::SafeToDispatch => "safe_to_dispatch",
                RecoveryAction::ReconcileOrAskHuman => "reconcile_or_ask_human",
                RecoveryAction::AlreadyDone => "already_done",
            };
            let op_state_str = match op_state {
                OpState::Unknown => "unknown",
                OpState::Requested => "requested",
                OpState::Admitted => "admitted",
                OpState::Started => "started",
                OpState::Observed => "observed",
                OpState::Reconciled => "reconciled",
            };
            let name = body(e)
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            json!({
                "name": name,
                "state": state,
                "op_state": op_state_str,
                "recovery": recovery,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use anybot_store::Event;
    use serde_json::json;

    use super::unfinished_tools;
    use crate::test_support::ev;

    fn at(seq: u64, kind: &str, body: &serde_json::Value) -> Event {
        Event {
            seq,
            at_ms: 0,
            data: ev(1, Some(1), kind, body),
        }
    }

    // FR-loop-17
    // INV-op-3
    #[test]
    fn tools_without_an_end_are_listed_as_maybe_or_not_run() {
        let events = vec![
            at(1, "tool.call", &json!({ "id": "a", "name": "shell" })),
            at(2, "tool.started", &json!({ "id": "a" })),
            at(3, "tool.finished", &json!({ "id": "a" })),
            at(4, "tool.call", &json!({ "id": "b", "name": "edit_file" })),
            at(5, "tool.started", &json!({ "id": "b" })),
            at(6, "tool.call", &json!({ "id": "c", "name": "read_file" })),
        ];
        let got = unfinished_tools(&events);
        assert_eq!(
            got,
            vec![
                json!({
                    "name": "edit_file",
                    "state": "maybe",
                    "op_state": "unknown",
                    "recovery": "reconcile_or_ask_human",
                }),
                json!({
                    "name": "read_file",
                    "state": "not_run",
                    "op_state": "requested",
                    "recovery": "safe_to_dispatch",
                }),
            ]
        );
    }

    fn plain(_: &anybot_provider::Request) -> crate::test_support::scripted::Reply {
        crate::test_support::scripted::Reply::text("好")
    }

    #[tokio::test]
    async fn a_turn_that_broke_is_closed_with_its_own_message_and_only_once() {
        let l = crate::test_support::lp::lp("turn-broke", vec![], None, plain).await;
        let started = ev(l.thread, Some(1), "turn.started", &json!({}));
        l.db.append(started).await.unwrap();
        let thread = l.agent.thread(l.thread).await.unwrap();
        l.agent.close_open(&thread, "turn_broke").await.unwrap();
        l.agent.close_open(&thread, "turn_broke").await.unwrap();
        let ends = l.bodies("turn.ended").await;
        assert_eq!(ends.len(), 1);
        assert_eq!(ends[0]["reason"], "failed");
        assert!(ends[0]["message"].as_str().unwrap().contains("turn_broke"));
    }
}
