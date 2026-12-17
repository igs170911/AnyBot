//! Does husky send a tool call's arguments in pieces, and how early is each step written?

use std::time::Instant;

use anybot_provider::husky::Husky;
use anybot_provider::{Backoff, Event, OpenAi, Request, Timeouts, Tool};
use serde_json::json;

fn tool() -> Tool {
    Tool {
        name: "press".into(),
        description: "Press buttons on the screen, one step per button, in one call".into(),
        parameters: json!({
            "type": "object",
            "properties": {
                "action": {"type": "string", "enum": ["batch"]},
                "steps": {"type": "array", "items": {"type": "object", "properties": {
                    "action": {"type": "string"},
                    "target": {"type": "string"},
                    "note": {"type": "string"}
                }, "required": ["action", "target"]}}
            },
            "required": ["action", "steps"]
        }),
    }
}

/// Where the first `n` steps are complete: the byte offset after the n-th top-level `}` in `steps`.
fn step_ends(s: &str) -> Vec<usize> {
    let (mut depth, mut out, mut in_str, mut esc) = (0i32, Vec::new(), false, false);
    for (i, c) in s.char_indices() {
        if in_str {
            match (esc, c) {
                (true, _) => esc = false,
                (_, '\\') => esc = true,
                (_, '"') => in_str = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => in_str = true,
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 1 {
                    out.push(i + 1);
                }
            }
            _ => {}
        }
    }
    out
}

// Measurement for #5b: run with --ignored --nocapture; prints timings only.
#[tokio::test]
#[ignore = "real husky; run by make check-all"]
async fn real_husky_tool_args_arrive_in_pieces() {
    let h = Husky::load().unwrap_or_else(|e| unreachable!("{e}"));
    let c = OpenAi::new(&h.url, Some(h.key), Timeouts::default(), Backoff::default())
        .unwrap_or_else(|e| unreachable!("{e:?}"));
    let runs = 1;
    for model in ["husky", "kleekai", "malamute"] {
        for run in 0..runs {
            let mut req = Request::ask(
                model,
                "Call the press tool exactly once, with action \"batch\" and 5 steps that press \
                 the buttons One, Two, Three, Four, Five in order (each step: action \"click\", \
                 target the button name, a short note). Do not write any text.",
            );
            req.tools = vec![tool()];
            let t0 = Instant::now();
            let mut rx = c.chat(&req);
            let (mut times, mut joined, mut whole) = (Vec::new(), String::new(), None);
            let mut first_text = None;
            while let Some(e) = rx.recv().await {
                match e {
                    Event::ToolArgsDelta { delta, .. } => {
                        joined.push_str(&delta);
                        times.push((t0.elapsed().as_millis(), joined.len()));
                    }
                    Event::ToolCall { args_json, .. } => {
                        whole = Some((t0.elapsed().as_millis(), args_json));
                    }
                    Event::TextDelta { .. } => {
                        first_text = first_text.or(Some(t0.elapsed().as_millis()));
                    }
                    Event::Error { kind, .. } => eprintln!("{model} #{run}: error {kind:?}"),
                    _ => {}
                }
            }
            let Some((done_ms, args)) = whole else {
                eprintln!("{model} #{run}: no tool call (text at {first_text:?})");
                continue;
            };
            assert!(times.len() >= 2, "{model}: only {} piece(s)", times.len());
            assert_eq!(joined, args, "{model}: the pieces join to the whole");
            let ends = step_ends(&args);
            let at = |off: usize| times.iter().find(|(_, n)| *n >= off).map(|(t, _)| *t);
            let a = args.find("\"action\"").unwrap_or(usize::MAX);
            let s = args.find("\"steps\"").unwrap_or(usize::MAX);
            eprintln!(
                "{model} #{run}: pieces={} first_piece={}ms last_piece={}ms call_done={}ms \
                 order={} step_done_ms={:?}",
                times.len(),
                times[0].0,
                times[times.len() - 1].0,
                done_ms,
                if a < s {
                    "action,steps"
                } else {
                    "steps,action"
                },
                ends.iter().map(|o| at(*o)).collect::<Vec<_>>(),
            );
        }
    }
}
