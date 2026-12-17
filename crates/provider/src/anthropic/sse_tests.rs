//! Tests of the Anthropic stream reader, payload by payload.

use serde_json::json;

use super::Parser;
use crate::error::ErrorKind;
use crate::types::{DoneReason, Event};

fn feed(p: &mut Parser, v: &serde_json::Value) -> (Vec<Event>, bool) {
    p.feed(&v.to_string()).unwrap()
}

fn text(t: &str) -> Event {
    Event::TextDelta { text: t.into() }
}

#[test]
fn a_text_delta_becomes_a_text_event_and_empty_text_is_dropped() {
    let mut p = Parser::default();
    let d = |t: &str| json!({"type": "content_block_delta", "index": 0, "delta": {"type": "text_delta", "text": t}});
    assert_eq!(feed(&mut p, &d("Hi")), (vec![text("Hi")], false));
    assert_eq!(feed(&mut p, &d("")), (vec![], false));
}

#[test]
fn thinking_and_its_signature_are_separate_events() {
    let mut p = Parser::default();
    let (ev, _) = feed(
        &mut p,
        &json!({"type": "content_block_delta", "index": 0,
        "delta": {"type": "thinking_delta", "thinking": "hmm"}}),
    );
    assert_eq!(ev, vec![Event::ThinkingDelta { text: "hmm".into() }]);
    let (ev, _) = feed(
        &mut p,
        &json!({"type": "content_block_delta", "index": 0,
        "delta": {"type": "signature_delta", "signature": "sig=="}}),
    );
    assert_eq!(
        ev,
        vec![Event::ThinkingSignature {
            signature: "sig==".into()
        }]
    );
    let (ev, _) = feed(
        &mut p,
        &json!({"type": "content_block_delta", "index": 0,
        "delta": {"type": "signature_delta", "signature": ""}}),
    );
    assert!(ev.is_empty());
}

#[test]
fn a_tool_call_is_sent_whole_when_its_block_stops_after_its_pieces() {
    let mut p = Parser::default();
    feed(
        &mut p,
        &json!({"type": "content_block_start", "index": 1,
        "content_block": {"type": "tool_use", "id": "toolu_1", "name": "shell"}}),
    );
    for part in [r#"{"comm"#, r#"and":"ls"}"#] {
        let (ev, _) = feed(
            &mut p,
            &json!({"type": "content_block_delta", "index": 1,
            "delta": {"type": "input_json_delta", "partial_json": part}}),
        );
        assert_eq!(
            ev,
            vec![Event::ToolArgsDelta {
                id: "toolu_1".into(),
                name: "shell".into(),
                delta: part.into()
            }],
            "the whole call waits for the block to stop"
        );
    }
    let (ev, over) = feed(&mut p, &json!({"type": "content_block_stop", "index": 1}));
    assert!(!over);
    assert_eq!(
        ev,
        vec![Event::ToolCall {
            id: "toolu_1".into(),
            name: "shell".into(),
            args_json: r#"{"command":"ls"}"#.into()
        }]
    );
}

#[test]
fn a_tool_call_without_arguments_gets_empty_object_arguments() {
    let mut p = Parser::default();
    feed(
        &mut p,
        &json!({"type": "content_block_start", "index": 0,
        "content_block": {"type": "tool_use", "id": "t", "name": "now"}}),
    );
    let (ev, _) = feed(&mut p, &json!({"type": "content_block_stop", "index": 0}));
    assert_eq!(
        ev,
        vec![Event::ToolCall {
            id: "t".into(),
            name: "now".into(),
            args_json: "{}".into()
        }]
    );
}

#[test]
fn tool_calls_in_parallel_blocks_keep_their_own_arguments() {
    let mut p = Parser::default();
    for (i, id) in [(0, "a"), (1, "b")] {
        feed(
            &mut p,
            &json!({"type": "content_block_start", "index": i,
            "content_block": {"type": "tool_use", "id": id, "name": "t"}}),
        );
    }
    feed(
        &mut p,
        &json!({"type": "content_block_delta", "index": 1,
        "delta": {"type": "input_json_delta", "partial_json": "{\"n\":2}"}}),
    );
    feed(
        &mut p,
        &json!({"type": "content_block_delta", "index": 0,
        "delta": {"type": "input_json_delta", "partial_json": "{\"n\":1}"}}),
    );
    let (a, _) = feed(&mut p, &json!({"type": "content_block_stop", "index": 0}));
    let (b, _) = feed(&mut p, &json!({"type": "content_block_stop", "index": 1}));
    assert!(
        matches!(&a[0], Event::ToolCall { id, args_json, .. } if id == "a" && args_json == "{\"n\":1}")
    );
    assert!(
        matches!(&b[0], Event::ToolCall { id, args_json, .. } if id == "b" && args_json == "{\"n\":2}")
    );
}

#[test]
fn stopping_a_text_block_sends_nothing() {
    let mut p = Parser::default();
    assert_eq!(
        feed(&mut p, &json!({"type": "content_block_stop", "index": 0})),
        (vec![], false)
    );
}

#[test]
fn the_stop_reasons_map_to_done_reasons() {
    for (api, want) in [
        ("end_turn", DoneReason::Stop),
        ("stop_sequence", DoneReason::Stop),
        ("max_tokens", DoneReason::Length),
        ("tool_use", DoneReason::ToolCalls),
        ("refusal", DoneReason::Other),
    ] {
        let mut p = Parser::default();
        assert!(!p.has_stop());
        feed(
            &mut p,
            &json!({"type": "message_delta", "delta": {"stop_reason": api}}),
        );
        assert!(p.has_stop());
        assert_eq!(
            p.finish().last(),
            Some(&Event::Done { reason: want }),
            "{api}"
        );
    }
}

#[test]
fn usage_from_the_start_and_the_end_are_merged_and_reported_once() {
    let mut p = Parser::default();
    feed(
        &mut p,
        &json!({"type": "message_start", "message": {"usage": {
        "input_tokens": 10, "output_tokens": 1, "cache_read_input_tokens": 4, "cache_creation_input_tokens": 2}}}),
    );
    feed(
        &mut p,
        &json!({"type": "message_delta", "delta": {"stop_reason": "end_turn"}, "usage": {"output_tokens": 30}}),
    );
    let done = p.finish();
    assert_eq!(
        done,
        vec![
            Event::Usage {
                input: 10,
                output: 30,
                cache_read: 4,
                cache_write: 2
            },
            Event::Done {
                reason: DoneReason::Stop
            },
        ]
    );
}

#[test]
fn without_any_usage_only_done_is_sent_and_it_says_other() {
    let mut p = Parser::default();
    assert_eq!(
        p.finish(),
        vec![Event::Done {
            reason: DoneReason::Other
        }]
    );
}

#[test]
fn message_stop_ends_the_stream() {
    let mut p = Parser::default();
    assert_eq!(
        feed(&mut p, &json!({"type": "message_stop"})),
        (vec![], true)
    );
}

// FR-prov-12
#[test]
fn an_error_event_becomes_an_error_of_its_kind() {
    for (code, kind) in [
        ("overloaded_error", ErrorKind::Temporary),
        ("authentication_error", ErrorKind::AuthInvalid),
        ("never_heard_of_it", ErrorKind::Other),
    ] {
        let mut p = Parser::default();
        let e = p
            .feed(&json!({"type": "error", "error": {"type": code, "message": "x"}}).to_string())
            .unwrap_err();
        assert_eq!(e.kind, kind, "{code}");
    }
}

#[test]
fn payloads_that_are_not_json_or_not_known_are_ignored() {
    let mut p = Parser::default();
    assert_eq!(p.feed("not json").unwrap(), (vec![], false));
    assert_eq!(p.feed("").unwrap(), (vec![], false));
    assert_eq!(p.feed(r#"{"type":"ping"}"#).unwrap(), (vec![], false));
    assert_eq!(p.feed(r#"{"no_type":1}"#).unwrap(), (vec![], false));
    assert!(
        p.feed(&format!("  {}  \n", json!({"type": "message_stop"})))
            .unwrap()
            .1
    );
}

#[test]
fn a_usage_that_is_not_an_object_counts_as_no_usage() {
    let mut p = Parser::default();
    feed(
        &mut p,
        &json!({"type": "message_delta", "delta": {}, "usage": null}),
    );
    assert_eq!(p.finish().len(), 1);
}
