//! A short record of what a turn did, for the check: its tool calls and their results from the event log,
//! shortened, and the newest pictures they took. The check reads this instead of the whole conversation.

use anybot_store::Event;
use serde_json::Value;

/// Most calls in the record (the newest), and most characters of a call's arguments and of a result.
const MOST_CALLS: usize = 40;
const ARGS_CHARS: usize = 160;
const RESULT_CHARS: usize = 300;
/// The newest results are kept longer: they are usually the proof (a trial answer, the page read back).
const NEWEST_RESULTS: usize = 5;
const NEWEST_CHARS: usize = 1500;
/// Most characters of the answers before a /check.
const BEFORE_CHARS: usize = 1500;
/// Pictures given to the check, the newest first.
pub(crate) const PICTURES: usize = 2;

fn body(e: &Event) -> Value {
    serde_json::from_str(&e.data.body).unwrap_or(Value::Null)
}

fn clip(s: &str, n: usize) -> String {
    let mut out: String = s.chars().take(n).collect();
    if s.chars().count() > n {
        out.push('…');
    }
    out
}

fn line_of(e: &Event, long: bool) -> Option<String> {
    let b = body(e);
    let name = b["name"].as_str().unwrap_or_default();
    match e.data.kind.as_str() {
        "tool.call" => Some(format!(
            "→ {name} {}",
            clip(&b["args"].to_string(), ARGS_CHARS)
        )),
        "tool.finished" => {
            let outcome = b["outcome"].as_str().unwrap_or_default();
            let text = b["text"].as_str().unwrap_or_default().replace('\n', " ");
            let n = if long { NEWEST_CHARS } else { RESULT_CHARS };
            Some(format!("← {name} {outcome}: {}", clip(&text, n)))
        }
        _ => None,
    }
}

/// The tool calls and results of turn `turn`, one line each, the newest [`MOST_CALLS`] calls.
pub(crate) fn record(events: &[Event], turn: i64) -> String {
    let mine: Vec<&Event> = events
        .iter()
        .filter(|e| e.data.turn_id == Some(turn))
        .collect();
    let results = mine
        .iter()
        .filter(|e| e.data.kind == "tool.finished")
        .count();
    let mut seen = 0;
    let lines: Vec<String> = mine
        .into_iter()
        .filter_map(|e| {
            seen += usize::from(e.data.kind == "tool.finished");
            line_of(e, seen + NEWEST_RESULTS > results)
        })
        .collect();
    let skip = lines.len().saturating_sub(MOST_CALLS * 2);
    lines[skip..].join("\n")
}

/// The picture files of turn `turn`, the newest first, at most [`PICTURES`].
pub(crate) fn pictures(events: &[Event], turn: i64) -> Vec<String> {
    let mine: Vec<Event> = events
        .iter()
        .filter(|e| e.data.turn_id == Some(turn))
        .cloned()
        .collect();
    crate::prompt::shots::newest(&mine)
        .into_iter()
        .map(|(_, id)| id)
        .take(PICTURES)
        .collect()
}

/// For a /check: the person's request before it and the answer that came last before this turn.
pub(crate) fn before(events: &[Event], turn: i64) -> (String, String) {
    let start = events
        .iter()
        .position(|e| e.data.turn_id == Some(turn))
        .unwrap_or(events.len());
    let earlier = &events[..start];
    let said: Vec<String> = earlier
        .iter()
        .filter(|e| e.data.kind == "chat.user")
        .filter_map(|e| body(e)["text"].as_str().map(str::to_owned))
        .collect();
    // the last message is the /check itself
    let request = said.iter().rev().nth(1).cloned().unwrap_or_default();
    let answer = earlier
        .iter()
        .rev()
        .find(|e| e.data.kind == "text.done")
        .and_then(|e| body(e)["text"].as_str().map(|t| clip(t, BEFORE_CHARS)))
        .unwrap_or_default();
    (clip(&request, BEFORE_CHARS), answer)
}

#[cfg(test)]
mod tests {
    use anybot_store::NewEvent;
    use serde_json::json;

    use super::*;

    fn ev(seq: u64, turn: Option<i64>, kind: &str, body: &Value) -> Event {
        let mut data = NewEvent::new(kind, "bot", body.to_string());
        data.turn_id = turn;
        Event {
            seq,
            at_ms: 0,
            data,
        }
    }

    fn log() -> Vec<Event> {
        let shot = json!({ "kind": "file", "file": { "id": "f1", "mime": "image/png" } });
        vec![
            ev(
                1,
                None,
                "chat.user",
                &json!({ "text": "把首頁標題改成 Hi" }),
            ),
            ev(2, Some(1), "text.done", &json!({ "text": "改好了" })),
            ev(3, None, "chat.user", &json!({ "text": "/check" })),
            ev(4, Some(2), "turn.started", &json!({})),
            ev(
                5,
                Some(2),
                "tool.call",
                &json!({ "name": "browser", "args": { "action": "screenshot" } }),
            ),
            ev(
                6,
                Some(2),
                "tool.finished",
                &json!({ "name": "browser", "outcome": "done", "text": "標題：Hi\n第二行", "detail": shot }),
            ),
        ]
    }

    #[test]
    fn the_record_holds_only_this_turns_calls_and_results() {
        let r = record(&log(), 2);
        assert_eq!(
            r,
            "→ browser {\"action\":\"screenshot\"}\n← browser done: 標題：Hi 第二行"
        );
        assert!(record(&log(), 1).is_empty());
        // only the newest results are kept long
        let long = "字".repeat(RESULT_CHARS + 10);
        let mut many = Vec::new();
        for i in 0..=NEWEST_RESULTS as u64 {
            let b = json!({ "name": "read_file", "outcome": "done", "text": long });
            many.push(ev(i, Some(3), "tool.finished", &b));
        }
        let lines: Vec<String> = record(&many, 3).lines().map(str::to_owned).collect();
        assert!(
            lines[0].ends_with('…') && !lines[1].ends_with('…'),
            "{lines:?}"
        );
        assert_eq!(pictures(&log(), 2), ["f1"]);
        assert!(pictures(&log(), 1).is_empty());
    }

    #[test]
    fn a_check_knows_the_request_and_the_answer_before_it() {
        let (request, answer) = before(&log(), 2);
        assert_eq!(
            (request.as_str(), answer.as_str()),
            ("把首頁標題改成 Hi", "改好了")
        );
        assert_eq!(clip("abcdef", 3), "abc…");
    }
}
