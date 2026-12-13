//! The tool calls of a turn as the check reads them, rebuilt from the turn's own events, so the same
//! events give the same answer after a restart (INV-rule-2).

use std::collections::HashMap;

use anybot_core::Run;
use anybot_store::Event;
use serde_json::Value;

/// One `Run` per finished tool call, in the order they ended.
pub(super) fn runs_of(events: &[Event]) -> Vec<Run> {
    let mut args: HashMap<String, Value> = HashMap::new();
    let mut runs = Vec::new();
    for e in events {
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
                runs.push(Run {
                    name: body
                        .get("name")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned(),
                    action: text("action"),
                    ok: body.get("outcome").and_then(Value::as_str) == Some("done"),
                    pictured: body
                        .get("detail")
                        .is_some_and(|d| crate::prompt::shots::picture_id(d).is_some()),
                    path: text("path"),
                    command: text("command"),
                    seq: Some(e.seq),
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

    fn event(kind: &str, body: &Value) -> Event {
        Event {
            seq: 1,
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

    fn call(id: &str, name: &str, args: &Value) -> Event {
        event(
            "tool.call",
            &json!({ "id": id, "name": name, "args": args }),
        )
    }

    fn finished(id: &str, name: &str, outcome: &str) -> Event {
        event(
            "tool.finished",
            &json!({ "id": id, "name": name, "outcome": outcome, "text": "" }),
        )
    }

    // INV-rule-2
    #[test]
    fn the_same_events_give_the_same_runs_every_time() {
        let events = vec![
            call("c1", "edit_file", &json!({ "path": "a.txt" })),
            finished("c1", "edit_file", "done"),
            call("c2", "shell", &json!({ "command": "cat a.txt" })),
            finished("c2", "shell", "failed"),
            call("c3", "computer", &json!({ "action": "click" })),
            finished("c3", "computer", "denied"),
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
        let mut ended = finished("c1", "edit_file", "done");
        ended.seq = 42;
        let runs = runs_of(&[call("c1", "edit_file", &json!({ "path": "a.txt" })), ended]);
        assert_eq!(runs[0].seq, Some(42));
    }

    // INV-rule-2
    #[test]
    fn a_call_without_its_result_is_not_a_run_and_a_bad_event_is_skipped() {
        let events = vec![
            call("c1", "edit_file", &json!({ "path": "a.txt" })),
            event("tool.finished", &json!("not an object")),
            finished("c2", "read_file", "done"),
        ];
        let runs = runs_of(&events);
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].name, "read_file");
        assert_eq!(runs[0].path, None, "the call of this result was never seen");
    }
}
