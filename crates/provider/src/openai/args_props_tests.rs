//! Property test: the argument pieces of a call join to its final arguments.

use proptest::prelude::*;
use serde_json::json;

use super::sse::{Parser, Step};
use crate::types::Event;

fn events(p: &mut Parser, v: &serde_json::Value) -> Vec<Event> {
    match p.feed(&v.to_string()) {
        Ok(Step::Events(e)) => e,
        other => panic!("unexpected {other:?}"),
    }
}

proptest! {
    // INV-provider-1
    #[test]
    fn the_pieces_of_each_call_join_to_its_final_arguments(
        a in prop::collection::vec(".{1,8}", 1..8),
        b in prop::collection::vec(".{1,8}", 1..8),
    ) {
        let mut p = Parser::default();
        let mut got = Vec::new();
        for (i, id) in ["c0", "c1"].into_iter().enumerate() {
            got.extend(events(&mut p, &json!({"choices": [{"delta": {"tool_calls":
                [{"index": i, "id": id, "function": {"name": "t", "arguments": ""}}]}}]})));
        }
        // Interleave the two calls' pieces, as a stream may.
        for k in 0..a.len().max(b.len()) {
            for (i, parts) in [&a, &b].into_iter().enumerate() {
                if let Some(s) = parts.get(k) {
                    got.extend(events(&mut p, &json!({"choices": [{"delta": {"tool_calls":
                        [{"index": i, "function": {"arguments": s}}]}}]})));
                }
            }
        }
        got.extend(events(&mut p, &json!({"choices": [{"delta": {}, "finish_reason": "tool_calls"}]})));
        for (id, parts) in [("c0", &a), ("c1", &b)] {
            let joined: String = got.iter().filter_map(|e| match e {
                Event::ToolArgsDelta { id: i, delta, .. } if i == id => Some(delta.as_str()),
                _ => None,
            }).collect();
            let whole = got.iter().find_map(|e| match e {
                Event::ToolCall { id: i, args_json, .. } if i == id => Some(args_json.clone()),
                _ => None,
            });
            prop_assert_eq!(Some(joined.clone()), whole);
            prop_assert_eq!(joined, parts.concat());
        }
    }
}
