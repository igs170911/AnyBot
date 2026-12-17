//! Property test: the argument pieces of a call join to its final arguments.

use proptest::prelude::*;
use serde_json::json;

use super::sse::Parser;
use crate::types::Event;

fn events(p: &mut Parser, v: &serde_json::Value) -> Vec<Event> {
    p.feed(&v.to_string()).map(|(e, _)| e).unwrap_or_default()
}

proptest! {
    // INV-provider-1
    #[test]
    fn the_pieces_of_each_call_join_to_its_final_arguments(
        parts in prop::collection::vec(".{1,8}", 1..10),
    ) {
        let mut p = Parser::default();
        let mut got = events(&mut p, &json!({"type": "content_block_start", "index": 1,
            "content_block": {"type": "tool_use", "id": "t1", "name": "x"}}));
        for s in &parts {
            got.extend(events(&mut p, &json!({"type": "content_block_delta", "index": 1,
                "delta": {"type": "input_json_delta", "partial_json": s}})));
        }
        got.extend(events(&mut p, &json!({"type": "content_block_stop", "index": 1})));
        let joined: String = got.iter().filter_map(|e| match e {
            Event::ToolArgsDelta { id, delta, .. } if id == "t1" => Some(delta.as_str()),
            _ => None,
        }).collect();
        let whole = got.iter().find_map(|e| match e {
            Event::ToolCall { args_json, .. } => Some(args_json.clone()),
            _ => None,
        });
        prop_assert_eq!(Some(joined.clone()), whole);
        prop_assert_eq!(joined, parts.concat());
    }
}
