//! The tool calls of a turn as the check reads them, rebuilt from the turn's own events, so the same
//! events give the same answer after a restart (INV-rule-2).

use std::collections::HashMap;

use anybot_core::Run;
use anybot_store::Event;
use serde_json::Value;

/// One `Run` per finished tool call, ordered by event `seq` with duplicate `seq` ignored (INV-rule-2).
pub(crate) fn runs_of(events: &[Event]) -> Vec<Run> {
    let mut ordered: Vec<&Event> = events.iter().collect();
    ordered.sort_by_key(|e| e.seq);
    ordered.dedup_by_key(|e| e.seq);

    let mut args: HashMap<String, Value> = HashMap::new();
    let mut runs = Vec::new();
    for e in ordered {
        let Ok(body) = serde_json::from_str::<Value>(&e.data.body) else {
            continue;
        };
        let Some(id) = body.get("id").and_then(Value::as_str) else {
            continue;
        };
        match e.data.kind.as_str() {
            "tool.call" => {
                let shown = body.get("args").cloned().unwrap_or(Value::Null);
                args.insert(id.to_owned(), shown);
            }
            "tool.finished" => {
                let call = args.remove(id).unwrap_or(Value::Null);
                let text = |key: &str| call.get(key).and_then(Value::as_str).map(str::to_owned);
                let detail = body.get("detail");
                runs.push(Run {
                    name: body
                        .get("name")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned(),
                    action: text("action"),
                    ok: body.get("outcome").and_then(Value::as_str) == Some("done"),
                    unseen: body.get("outcome").and_then(Value::as_str) == Some("unknown"),
                    no_effect: detail.and_then(|d| d.get("effect")).and_then(Value::as_str)
                        == Some("none"),
                    hash: detail
                        .and_then(|d| d.get("sha256"))
                        .and_then(Value::as_str)
                        .map(str::to_owned),
                    pictured: detail.is_some_and(|d| crate::prompt::shots::picture_id(d).is_some()),
                    path: text("path"),
                    command: text("command"),
                    seq: Some(e.seq),
                    call_id: Some(id.to_owned()),
                    machine: text("machine"),
                    truncated: body
                        .get("truncated")
                        .and_then(Value::as_bool)
                        .unwrap_or(false)
                        || detail
                            .and_then(|d| d.get("truncated"))
                            .and_then(Value::as_bool)
                            .unwrap_or(false),
                });
            }
            _ => {}
        }
    }
    runs
}

#[cfg(test)]
mod tests {
    use super::*;
    use anybot_store::NewEvent;
    use serde_json::json;

    fn event_at(seq: u64, kind: &str, body: &Value) -> Event {
        Event {
            seq,
            at_ms: 0,
            data: NewEvent {
                bot_id: None,
                thread_id: Some(1),
                turn_id: Some(1),
                step: Some(1),
                kind: kind.to_owned(),
                actor: "bot".to_owned(),
                body: body.to_string(),
                v: 1,
                client_id: None,
            },
        }
    }

    fn call(seq: u64, id: &str, name: &str, args: &Value) -> Event {
        event_at(
            seq,
            "tool.call",
            &json!({ "id": id, "name": name, "args": args }),
        )
    }

    fn finished(seq: u64, id: &str, name: &str, outcome: &str) -> Event {
        event_at(
            seq,
            "tool.finished",
            &json!({ "id": id, "name": name, "outcome": outcome, "text": "" }),
        )
    }

    // INV-rule-2
    // INV-tool-3
    #[test]
    fn an_outcome_never_reported_is_unseen_and_not_ok() {
        let runs = runs_of(&[
            call(1, "c1", "edit_file", &json!({ "path": "a.txt" })),
            finished(2, "c1", "edit_file", "unknown"),
        ]);
        assert_eq!(runs.len(), 1);
        assert!(runs[0].unseen && !runs[0].ok);
    }

    #[test]
    fn the_same_events_give_the_same_runs_every_time() {
        let events = vec![
            call(1, "c1", "edit_file", &json!({ "path": "a.txt" })),
            finished(2, "c1", "edit_file", "done"),
            call(3, "c2", "shell", &json!({ "command": "cat a.txt" })),
            finished(4, "c2", "shell", "failed"),
            call(5, "c3", "computer", &json!({ "action": "click" })),
            finished(6, "c3", "computer", "denied"),
        ];
        let first = runs_of(&events);
        assert_eq!(first, runs_of(&events));
        assert_eq!(first.len(), 3);
        assert_eq!(first[0].path.as_deref(), Some("a.txt"));
        assert!(first[0].ok);
        assert_eq!(first[1].command.as_deref(), Some("cat a.txt"));
        assert!(!first[1].ok, "a failed command is not a check");
        assert_eq!(first[2].action.as_deref(), Some("click"));
        assert!(!first[2].ok, "a denied call changed nothing");
    }

    // INV-rule-2
    #[test]
    fn a_run_names_the_event_that_ended_it() {
        let runs = runs_of(&[
            call(1, "c1", "edit_file", &json!({ "path": "a.txt" })),
            finished(42, "c1", "edit_file", "done"),
        ]);
        assert_eq!(runs[0].seq, Some(42));
        assert_eq!(runs[0].call_id.as_deref(), Some("c1"));
    }

    // INV-rule-2
    #[test]
    fn a_call_without_its_result_is_not_a_run_and_a_bad_event_is_skipped() {
        let events = vec![
            call(1, "c1", "edit_file", &json!({ "path": "a.txt" })),
            event_at(2, "tool.finished", &json!("not an object")),
            finished(3, "c2", "read_file", "done"),
        ];
        let runs = runs_of(&events);
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].name, "read_file");
        assert_eq!(runs[0].path, None, "the call of this result was never seen");
    }

    // INV-rule-2
    #[test]
    fn out_of_order_and_duplicate_events_replay_identically() {
        let e1 = call(1, "c1", "edit_file", &json!({ "path": "a.txt" }));
        let e2 = finished(2, "c1", "edit_file", "done");
        let e3 = call(3, "c2", "read_file", &json!({ "path": "a.txt" }));
        let e4 = finished(4, "c2", "read_file", "done");
        let ordered = runs_of(&[e1.clone(), e2.clone(), e3.clone(), e4.clone()]);
        let shuffled_dups = runs_of(&[e4, e2.clone(), e3, e1, e2]);
        assert_eq!(ordered, shuffled_dups);
        assert_eq!(ordered.len(), 2);
    }

    // INV-tool-4
    #[test]
    fn a_result_the_executor_cut_is_truncated_for_the_check() {
        let runs = runs_of(&[
            call(1, "c1", "read_file", &json!({ "path": "a.txt" })),
            event_at(
                2,
                "tool.finished",
                &json!({ "id": "c1", "name": "read_file", "outcome": "done", "text": "...", "truncated": true }),
            ),
        ]);
        assert!(runs[0].truncated);
    }

    // INV-tool-5
    #[test]
    fn a_browser_step_with_no_effect_is_marked_so() {
        let runs = runs_of(&[
            call(1, "c1", "browser", &json!({ "action": "click" })),
            event_at(
                2,
                "tool.finished",
                &json!({ "id": "c1", "name": "browser", "outcome": "done", "text": "", "detail": { "effect": "none" } }),
            ),
        ]);
        assert!(runs[0].no_effect);
    }

    // INV-rule-2
    #[test]
    fn stopped_unknown_and_truncated_events_never_produce_valid_checks() {
        let events = vec![
            call(1, "c1", "read_file", &json!({ "path": "a.txt" })),
            finished(2, "c1", "read_file", "stopped"),
            call(3, "c2", "read_file", &json!({ "path": "a.txt" })),
            finished(4, "c2", "read_file", "timeout"),
            call(5, "c3", "read_file", &json!({ "path": "a.txt" })),
            event_at(
                6,
                "tool.finished",
                &json!({
                    "id": "c3",
                    "name": "read_file",
                    "outcome": "done",
                    "text": "...",
                    "detail": { "truncated": true }
                }),
            ),
        ];
        let runs = runs_of(&events);
        assert_eq!(runs.len(), 3);
        assert!(!runs[0].ok, "stopped (cancel) is not ok");
        assert!(!runs[1].ok, "unknown/timeout outcome is not ok");
        assert!(runs[2].truncated, "truncated detail is preserved");
    }
}
