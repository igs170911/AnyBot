//! Tests of the OpenAI-style stream reader, chunk by chunk.

use serde_json::json;

use super::{Parser, Step};
use crate::error::ErrorKind;
use crate::types::{DoneReason, Event, Usage};

fn feed(p: &mut Parser, v: &serde_json::Value) -> Vec<Event> {
    match p.feed(&v.to_string()).unwrap() {
        Step::Events(e) => e,
        Step::End => panic!("ended"),
    }
}

fn delta(d: &serde_json::Value) -> serde_json::Value {
    json!({"choices": [{"delta": d}]})
}

fn finish(reason: &str) -> serde_json::Value {
    json!({"choices": [{"delta": {}, "finish_reason": reason}]})
}

#[test]
fn done_ends_the_stream_even_with_blanks_around() {
    let mut p = Parser::default();
    assert_eq!(p.feed("[DONE]").unwrap(), Step::End);
    assert_eq!(p.feed("  [DONE]\n").unwrap(), Step::End);
}

#[test]
fn text_and_both_spellings_of_reasoning_are_events() {
    let mut p = Parser::default();
    assert_eq!(
        feed(&mut p, &delta(&json!({"content": "Hi"}))),
        vec![Event::TextDelta { text: "Hi".into() }]
    );
    assert_eq!(
        feed(&mut p, &delta(&json!({"reasoning_content": "a"}))),
        vec![Event::ThinkingDelta { text: "a".into() }]
    );
    assert_eq!(
        feed(&mut p, &delta(&json!({"reasoning": "b"}))),
        vec![Event::ThinkingDelta { text: "b".into() }]
    );
    assert!(
        feed(
            &mut p,
            &delta(&json!({"content": "", "reasoning_content": ""}))
        )
        .is_empty()
    );
    assert!(feed(&mut p, &delta(&json!({"content": null}))).is_empty());
}

#[test]
fn reasoning_comes_before_the_text_of_the_same_chunk() {
    let mut p = Parser::default();
    let ev = feed(
        &mut p,
        &delta(&json!({"reasoning_content": "think", "content": "say"})),
    );
    assert!(
        matches!(ev[0], Event::ThinkingDelta { .. }) && matches!(ev[1], Event::TextDelta { .. })
    );
}

#[test]
fn a_tool_call_arrives_in_pieces_and_is_sent_when_the_finish_reason_comes() {
    let mut p = Parser::default();
    assert!(feed(&mut p, &delta(&json!({"tool_calls": [{"index": 0, "id": "call_1", "function": {"name": "sh", "arguments": ""}}]}))).is_empty());
    let piece = |name: &str, args: &str| Event::ToolArgsDelta {
        id: "call_1".into(),
        name: name.into(),
        delta: args.into(),
    };
    assert_eq!(
        feed(
            &mut p,
            &delta(
                &json!({"tool_calls": [{"index": 0, "function": {"name": "ell", "arguments": "{\"c\":"}}]})
            )
        ),
        vec![piece("shell", "{\"c\":")]
    );
    assert_eq!(
        feed(
            &mut p,
            &delta(&json!({"tool_calls": [{"index": 0, "function": {"arguments": "1}"}}]}))
        ),
        vec![piece("shell", "1}")]
    );
    assert!(!p.has_finish());
    let ev = feed(&mut p, &finish("tool_calls"));
    assert_eq!(
        ev,
        vec![Event::ToolCall {
            id: "call_1".into(),
            name: "shell".into(),
            args_json: "{\"c\":1}".into()
        }]
    );
    assert!(p.has_finish());
    assert_eq!(
        p.finish(),
        vec![Event::Done {
            reason: DoneReason::ToolCalls
        }],
        "sent only once"
    );
}

#[test]
fn parallel_tool_calls_come_out_in_index_order_and_empty_arguments_become_an_object() {
    let mut p = Parser::default();
    feed(
        &mut p,
        &delta(&json!({"tool_calls": [
        {"index": 1, "id": "b", "function": {"name": "two"}},
        {"index": 0, "id": "a", "function": {"name": "one"}}]})),
    );
    let ev = feed(&mut p, &finish("tool_calls"));
    let ids: Vec<&str> = ev
        .iter()
        .map(|e| match e {
            Event::ToolCall { id, args_json, .. } => {
                assert_eq!(args_json, "{}");
                id.as_str()
            }
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(ids, ["a", "b"]);
}

#[test]
fn calls_left_open_are_flushed_at_the_end() {
    let mut p = Parser::default();
    feed(
        &mut p,
        &delta(
            &json!({"tool_calls": [{"index": 0, "id": "x", "function": {"name": "n", "arguments": "{}"}}]}),
        ),
    );
    let end = p.finish();
    assert!(matches!(&end[0], Event::ToolCall { id, .. } if id == "x"));
    assert_eq!(
        end.last(),
        Some(&Event::Done {
            reason: DoneReason::Other
        })
    );
}

#[test]
fn the_finish_reasons_map_to_done_reasons() {
    for (api, want) in [
        ("stop", DoneReason::Stop),
        ("length", DoneReason::Length),
        ("tool_calls", DoneReason::ToolCalls),
        ("function_call", DoneReason::ToolCalls),
        ("content_filter", DoneReason::Other),
    ] {
        let mut p = Parser::default();
        feed(&mut p, &finish(api));
        assert_eq!(p.finish(), vec![Event::Done { reason: want }], "{api}");
    }
}

#[test]
fn usage_is_reported_before_done_with_cached_tokens_from_either_field() {
    let mut p = Parser::default();
    feed(
        &mut p,
        &json!({"choices": [], "usage": {
        "prompt_tokens": 12, "completion_tokens": 5, "prompt_tokens_details": {"cached_tokens": 8}}}),
    );
    assert_eq!(
        p.finish(),
        vec![
            Event::Usage {
                input: 4,
                output: 5,
                cache_read: 8,
                cache_write: 0
            },
            Event::Done {
                reason: DoneReason::Other
            },
        ]
    );
    let mut q = Parser::default();
    feed(
        &mut q,
        &json!({"usage": {"prompt_tokens": 3, "completion_tokens": 1, "prompt_cache_hit_tokens": 2}}),
    );
    let u = Usage {
        input: 1,
        output: 1,
        cache_read: 2,
        cache_write: 0,
    };
    assert_eq!(u.input_total(), 3);
    assert_eq!(
        q.finish()[0],
        Event::Usage {
            input: u.input,
            output: u.output,
            cache_read: u.cache_read,
            cache_write: u.cache_write
        }
    );
}

// INV-usage-1
#[test]
fn openai_cached_tokens_are_not_double_counted_in_input_total() {
    let mut p = Parser::default();
    feed(
        &mut p,
        &json!({"choices": [], "usage": {
            "prompt_tokens": 10_000,
            "completion_tokens": 250,
            "prompt_tokens_details": {"cached_tokens": 8_000}
        }}),
    );
    let events = p.finish();
    assert_eq!(
        events[0],
        Event::Usage {
            input: 2_000,
            output: 250,
            cache_read: 8_000,
            cache_write: 0,
        }
    );
    let u = Usage {
        input: 2_000,
        output: 250,
        cache_read: 8_000,
        cache_write: 0,
    };
    assert_eq!(u.input_total(), 10_000);
}

#[test]
fn a_usage_missing_numbers_counts_zero() {
    let mut p = Parser::default();
    feed(&mut p, &json!({"usage": {}}));
    assert_eq!(
        p.finish()[0],
        Event::Usage {
            input: 0,
            output: 0,
            cache_read: 0,
            cache_write: 0
        }
    );
}

// FR-prov-12
#[test]
fn an_error_object_stops_the_stream_with_a_kind_from_its_code_or_type() {
    for (err, kind) in [
        (
            json!({"code": "insufficient_quota"}),
            ErrorKind::QuotaExceeded,
        ),
        (json!({"type": "rate_limit_exceeded"}), ErrorKind::Temporary),
        (json!({"code": "mystery"}), ErrorKind::Other),
        (json!({"message": "no code"}), ErrorKind::Other),
        (json!("model crashed"), ErrorKind::Other),
        (json!("insufficient_quota"), ErrorKind::QuotaExceeded),
    ] {
        let mut p = Parser::default();
        let e = p.feed(&json!({"error": err}).to_string()).unwrap_err();
        assert_eq!(e.kind, kind);
    }
}

#[test]
fn chunks_that_are_not_json_or_have_no_choices_say_nothing() {
    let mut p = Parser::default();
    assert_eq!(p.feed("garbage").unwrap(), Step::Events(vec![]));
    assert_eq!(p.feed("").unwrap(), Step::Events(vec![]));
    assert!(feed(&mut p, &json!({"choices": []})).is_empty());
}

#[test]
fn an_error_in_the_stream_tells_what_the_service_said() {
    for err in [json!("model crashed"), json!({"message": "model crashed"})] {
        let e = Parser::default()
            .feed(&json!({"error": err}).to_string())
            .unwrap_err();
        assert!(e.message.contains("model crashed"), "{}", e.message);
    }
}

#[test]
fn an_empty_error_field_is_no_error() {
    let mut p = Parser::default();
    let said = vec![Event::TextDelta { text: "Hi".into() }];
    for e in [json!(null), json!(""), json!(false)] {
        let chunk = json!({"error": e, "choices": [{"delta": {"content": "Hi"}}]});
        assert_eq!(feed(&mut p, &chunk), said, "{e}");
    }
}
