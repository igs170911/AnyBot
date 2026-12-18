//! High-signal non-chat evidence extraction for background memory curation (`INV-curate-2`).
//!
//! Pulls only the latest non-empty `work.notes` plus bounded, deduplicated
//! high-signal `tool.finished` summaries (failures/denials and key collaboration
//! or automation outcomes), skipping stopped calls and noisy read-only dumps.

use std::collections::HashSet;

use anybot_store::Event;
use anybot_tools::{NOTES_EVENT, notes_text};
use serde_json::Value;

use crate::words;

/// Default character budget for all extracted evidence per curation batch.
pub(crate) const EVIDENCE_CHARS: usize = 2_000;
/// Maximum characters kept from the latest `work.notes` snapshot.
const NOTE_CHARS: usize = 800;
/// Maximum characters kept from one `tool.finished` snippet.
const TOOL_LINE_CHARS: usize = 220;

/// Tools whose successful outputs carry durable project/collaboration facts.
const HIGH_SIGNAL_DONE: &[&str] = &["ask_bot", "workflow", "use_skill", "shell"];

/// Tools whose outputs are pure noise or raw file dumps for long-term curation.
const NOISE_TOOLS: &[&str] = &[
    "now",
    "wait",
    "work_notes",
    "recall",
    "remember",
    "update_note",
    "forget",
    "read_result",
    "read_file",
    "list_files",
    "search_files",
];

fn truncate_chars(text: &str, limit: usize) -> String {
    text.chars().take(limit).collect()
}

fn compact_line(text: &str, limit: usize) -> String {
    let joined = text.split_whitespace().collect::<Vec<_>>().join(" ");
    truncate_chars(&joined, limit)
}

/// Latest non-empty `work.notes` text in `events`, truncated to `limit` chars.
pub(crate) fn latest_notes(events: &[Event], limit: usize) -> Option<String> {
    events
        .iter()
        .rev()
        .filter(|e| e.data.kind == NOTES_EVENT)
        .find_map(|e| {
            let v: Value = serde_json::from_str(&e.data.body).ok()?;
            let text = notes_text(&v)?;
            let trimmed = text.trim();
            (!trimmed.is_empty()).then(|| truncate_chars(trimmed, limit))
        })
}

fn tool_line(e: &Event) -> Option<(String, String)> {
    if e.data.kind != "tool.finished" {
        return None;
    }
    let v: Value = serde_json::from_str(&e.data.body).ok()?;
    if v.get("cancelled").and_then(Value::as_bool) == Some(true) {
        return None;
    }
    let outcome = v.get("outcome").and_then(Value::as_str).unwrap_or("");
    if outcome == "stopped" || outcome.is_empty() {
        return None;
    }
    let name = v.get("name").and_then(Value::as_str).unwrap_or("").trim();
    if name.is_empty() || NOISE_TOOLS.contains(&name) {
        return None;
    }
    let text = v.get("text").and_then(Value::as_str).unwrap_or("").trim();
    if text.is_empty() {
        return None;
    }
    let snippet = compact_line(text, TOOL_LINE_CHARS);
    if snippet.is_empty() {
        return None;
    }
    let line = match outcome {
        "failed" | "denied" => words::curate_tool_failed(name, &snippet),
        "done" if HIGH_SIGNAL_DONE.contains(&name) => words::curate_tool_done(name, &snippet),
        _ => return None,
    };
    let key = format!("{name}\u{0}{outcome}\u{0}{snippet}");
    Some((key, line))
}

/// Extract bounded, deduplicated high-signal evidence from one curation batch (`INV-curate-2`).
///
/// The returned string is always at most `budget` characters.
pub(crate) fn extract(events: &[Event], budget: usize) -> String {
    if budget == 0 {
        return String::new();
    }
    let mut lines: Vec<String> = Vec::new();
    let mut used = 0usize;

    if let Some(notes) = latest_notes(events, NOTE_CHARS.min(budget)) {
        let line = words::curate_notes(&notes);
        let len = line.chars().count();
        if len <= budget {
            used += len;
            lines.push(line);
        }
    }

    let mut seen: HashSet<String> = HashSet::new();
    for e in events {
        let Some((key, line)) = tool_line(e) else {
            continue;
        };
        if !seen.insert(key) {
            continue;
        }
        let sep = if lines.is_empty() { 0 } else { 1 };
        let len = line.chars().count();
        if used + sep + len > budget {
            break;
        }
        used += sep + len;
        lines.push(line);
    }

    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use anybot_store::{Event, NewEvent};
    use anybot_tools::NOTES_EVENT;
    use proptest::prelude::*;
    use serde_json::json;

    use super::{EVIDENCE_CHARS, extract, latest_notes};

    fn ev(seq: u64, kind: &str, body: &serde_json::Value) -> Event {
        Event {
            seq,
            at_ms: 0,
            data: NewEvent::new(kind, "bot", body.to_string()),
        }
    }

    // INV-curate-2
    #[test]
    fn keeps_only_latest_work_notes_filters_noise_and_deduplicates_tools() {
        let events = vec![
            ev(1, NOTES_EVENT, &json!({ "text": "舊草稿：待定" })),
            ev(
                2,
                "tool.finished",
                &json!({ "name": "read_file", "outcome": "done", "text": "huge file dump" }),
            ),
            ev(
                3,
                "tool.finished",
                &json!({ "name": "now", "outcome": "done", "text": "2026-12-18" }),
            ),
            ev(
                4,
                "tool.finished",
                &json!({ "name": "shell", "outcome": "stopped", "text": "interrupted" }),
            ),
            ev(
                5,
                "tool.finished",
                &json!({ "name": "shell", "outcome": "failed", "text": "missing docker daemon" }),
            ),
            ev(
                6,
                "tool.finished",
                &json!({ "name": "shell", "outcome": "failed", "text": "missing docker daemon" }),
            ),
            ev(
                7,
                "tool.finished",
                &json!({ "name": "ask_bot", "outcome": "done", "text": "財務建議走方案 B" }),
            ),
            ev(8, NOTES_EVENT, &json!({ "text": "最終決定：採用方案 B" })),
        ];
        assert_eq!(
            latest_notes(&events, 200).as_deref(),
            Some("最終決定：採用方案 B")
        );
        let out = extract(&events, EVIDENCE_CHARS);
        assert!(out.contains("最終決定：採用方案 B"), "{out}");
        assert!(!out.contains("舊草稿"), "old notes must not leak: {out}");
        assert!(!out.contains("huge file dump"), "read_file noise filtered");
        assert!(!out.contains("2026-12-18"), "now noise filtered");
        assert!(!out.contains("interrupted"), "stopped calls filtered");
        assert_eq!(
            out.matches("missing docker daemon").count(),
            1,
            "duplicate tool errors must be deduplicated"
        );
        assert!(out.contains("財務建議走方案 B"), "{out}");
    }

    proptest! {
        // INV-curate-2
        #[test]
        fn extract_always_respects_budget_and_deduplicates(
            notes in prop::collection::vec("[a-zA-Z0-9 ]{0,120}", 0..5),
            tools in prop::collection::vec("[a-zA-Z0-9 ]{1,80}", 0..10),
            budget in 0usize..600,
        ) {
            let mut events = Vec::new();
            let mut seq = 1u64;
            for n in &notes {
                events.push(ev(seq, NOTES_EVENT, &json!({ "text": n })));
                seq += 1;
            }
            for t in &tools {
                events.push(ev(
                    seq,
                    "tool.finished",
                    &json!({ "name": "shell", "outcome": "failed", "text": t }),
                ));
                seq += 1;
            }
            let out = extract(&events, budget);
            prop_assert!(out.chars().count() <= budget);
        }
    }
}
