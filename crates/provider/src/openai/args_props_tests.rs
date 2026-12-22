//! Property test: the argument pieces of a call join to its final arguments.

use proptest::prelude::*;
use serde_json::{Value, json};

use super::sse::{Parser, Step};
use crate::types::Event;

fn events(p: &mut Parser, v: &Value) -> Vec<Event> {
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

/// How a service that says nothing useful in `index` numbers its calls.
#[derive(Debug, Clone, Copy)]
enum Index {
    Missing,
    AlwaysZero,
    Counted,
}

fn index() -> impl Strategy<Value = Index> {
    prop_oneof![
        Just(Index::Missing),
        Just(Index::AlwaysZero),
        Just(Index::Counted)
    ]
}

fn chunk(at: Index, i: usize, mut call: Value) -> Value {
    match at {
        Index::Missing => {}
        Index::AlwaysZero => call["index"] = json!(0),
        Index::Counted => call["index"] = json!(i),
    }
    json!({"choices": [{"delta": {"tool_calls": [call]}}]})
}

/// The calls that `chunks` add up to, as `(id, name, arguments)`.
fn calls(chunks: impl IntoIterator<Item = Value>) -> Vec<(String, String, String)> {
    let mut p = Parser::default();
    let mut got: Vec<Event> = chunks
        .into_iter()
        .flat_map(|c| events(&mut p, &c))
        .collect();
    got.extend(p.finish());
    got.into_iter()
        .filter_map(|e| match e {
            Event::ToolCall {
                id,
                name,
                args_json,
            } => Some((id, name, args_json)),
            _ => None,
        })
        .collect()
}

proptest! {
    // INV-provider-3
    #[test]
    fn calls_with_their_own_ids_stay_apart_however_they_are_numbered(
        at in index(),
        args in prop::collection::vec(prop::collection::vec("[a-z]{1,4}", 1..4), 1..5),
    ) {
        let mut chunks = Vec::new();
        for (i, pieces) in args.iter().enumerate() {
            chunks.push(chunk(at, i, json!({"id": format!("c{i}"), "function": {"name": format!("t{i}")}})));
            chunks.extend(pieces.iter().map(|s| chunk(at, i, json!({"function": {"arguments": s}}))));
        }
        let want: Vec<_> = args.iter().enumerate()
            .map(|(i, pieces)| (format!("c{i}"), format!("t{i}"), pieces.concat()))
            .collect();
        prop_assert_eq!(calls(chunks), want);
    }

    // INV-provider-3
    #[test]
    fn a_call_whose_pieces_carry_new_ids_stays_one_call(
        pieces in prop::collection::vec("[a-z]{1,4}", 1..6),
    ) {
        let first = chunk(Index::AlwaysZero, 0, json!({"id": "r0", "function": {"name": "t"}}));
        let rest = pieces.iter().enumerate().map(|(k, s)| {
            chunk(Index::AlwaysZero, 0, json!({"id": format!("r{}", k + 1), "function": {"arguments": s}}))
        });
        let got = calls(std::iter::once(first).chain(rest));
        prop_assert_eq!(got, vec![("r0".to_owned(), "t".to_owned(), pieces.concat())]);
    }
}
