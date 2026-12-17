//! Tests of the request and message types the adapters share.

use serde_json::json;

use super::*;
use crate::ProviderError;

fn msg(parts: Vec<Part>) -> Message {
    Message {
        role: Role::User,
        content: parts,
    }
}

fn image() -> Part {
    Part::Image {
        name: "cat.png".into(),
        mime: "image/png".into(),
        data: vec![1, 2],
    }
}

#[test]
fn a_text_message_has_one_text_part_and_no_image_or_tools() {
    let m = Message::text(Role::Assistant, "hello");
    assert_eq!(m.role, Role::Assistant);
    assert_eq!(m.content, vec![Part::Text("hello".into())]);
    assert!(!m.has_image() && !m.has_tools());
    assert_eq!(m.text_joined(), "hello");
}

#[test]
fn an_image_part_is_found_among_others() {
    assert!(msg(vec![Part::Text("a".into()), image()]).has_image());
    assert!(!msg(vec![Part::Text("a".into())]).has_image());
}

#[test]
fn tool_use_and_tool_result_both_count_as_tools() {
    let call = Part::ToolUse {
        id: "1".into(),
        name: "sh".into(),
        args_json: "{}".into(),
    };
    let result = Part::ToolResult {
        id: "1".into(),
        content: "ok".into(),
        is_error: false,
    };
    assert!(msg(vec![call]).has_tools());
    assert!(msg(vec![result]).has_tools());
    assert!(
        !msg(vec![
            image(),
            Part::Thinking {
                text: "t".into(),
                signature: "s".into()
            }
        ])
        .has_tools()
    );
}

#[test]
fn text_joined_puts_one_part_per_line_and_describes_what_text_cannot_carry() {
    let m = msg(vec![
        Part::Text("look".into()),
        image(),
        Part::ToolUse {
            id: "1".into(),
            name: "sh".into(),
            args_json: r#"{"c":1}"#.into(),
        },
        Part::ToolResult {
            id: "1".into(),
            content: "done".into(),
            is_error: true,
        },
    ]);
    let want = [
        "look",
        &crate::words::image_left_out("cat.png"),
        &crate::words::tool_call("sh", r#"{"c":1}"#),
        "done",
    ]
    .join("\n");
    assert_eq!(m.text_joined(), want);
}

#[test]
fn thinking_and_empty_parts_leave_no_blank_lines() {
    let m = msg(vec![
        Part::Thinking {
            text: "secret".into(),
            signature: "s".into(),
        },
        Part::Text(String::new()),
        Part::Text("answer".into()),
    ]);
    assert_eq!(m.text_joined(), "answer");
    assert_eq!(msg(vec![]).text_joined(), "");
}

#[test]
fn an_ask_request_is_one_user_message_with_defaults() {
    let r = Request::ask("gpt-x", "hi");
    assert_eq!(r.model, "gpt-x");
    assert_eq!(r.messages, vec![Message::text(Role::User, "hi")]);
    assert!(
        r.tools.is_empty() && r.max_tokens.is_none() && r.session.is_none() && r.host.is_none()
    );
    assert_eq!(r.thinking, Thinking::Auto);
    assert_eq!(Thinking::default(), Thinking::Auto);
}

#[test]
fn only_output_events_show_the_model_has_started() {
    assert!(Event::TextDelta { text: "a".into() }.is_output());
    assert!(Event::ThinkingDelta { text: "a".into() }.is_output());
    assert!(
        Event::ToolArgsDelta {
            id: "1".into(),
            name: "n".into(),
            delta: "{".into()
        }
        .is_output()
    );
    assert!(
        Event::ToolCall {
            id: "1".into(),
            name: "n".into(),
            args_json: "{}".into()
        }
        .is_output()
    );
    for e in [
        Event::Usage {
            input: 1,
            output: 1,
            cache_read: 0,
            cache_write: 0,
        },
        Event::ThinkingSignature {
            signature: "s".into(),
        },
        Event::Notice { text: "n".into() },
        Event::Note { text: "n".into() },
        Event::Done {
            reason: DoneReason::Stop,
        },
        Event::PlanUsage {
            kind: "five_hour".into(),
            percent: Some(10.0),
            resets_at_ms: None,
            status: "allowed".into(),
        },
    ] {
        assert!(!e.is_output(), "{e:?}");
    }
}

// FR-prov-12
#[test]
fn an_error_event_carries_the_kind_and_message_of_the_error() {
    let e = Event::error(ProviderError::new(ErrorKind::QuotaExceeded));
    let Event::Error { kind, message } = e else {
        panic!("not an error event");
    };
    assert_eq!(kind, ErrorKind::QuotaExceeded);
    assert_eq!(message, ErrorKind::QuotaExceeded.label());
}

#[test]
fn events_are_tagged_by_type_in_snake_case_json() {
    let v = serde_json::to_value(Event::TextDelta { text: "x".into() }).unwrap();
    assert_eq!(v, json!({"type": "text_delta", "text": "x"}));
    let v = serde_json::to_value(Event::Done {
        reason: DoneReason::ToolCalls,
    })
    .unwrap();
    assert_eq!(v, json!({"type": "done", "reason": "tool_calls"}));
    let v = serde_json::to_value(Event::Usage {
        input: 1,
        output: 2,
        cache_read: 3,
        cache_write: 4,
    })
    .unwrap();
    assert_eq!(v["cache_write"], 4);
}

#[test]
fn roles_and_usage_serialize_plainly() {
    assert_eq!(serde_json::to_value(Role::System).unwrap(), json!("system"));
    assert_eq!(
        serde_json::to_value(Usage::default()).unwrap(),
        json!({"input": 0, "output": 0, "cache_read": 0, "cache_write": 0})
    );
}

mod output_props {
    use super::*;
    use proptest::prelude::*;

    fn any_event() -> impl Strategy<Value = Event> {
        prop_oneof![
            ".{0,4}".prop_map(|text| Event::TextDelta { text }),
            ".{0,4}".prop_map(|text| Event::ThinkingDelta { text }),
            ".{0,4}".prop_map(|delta| Event::ToolArgsDelta {
                id: "1".into(),
                name: "n".into(),
                delta
            }),
            ".{0,4}".prop_map(|args_json| Event::ToolCall {
                id: "1".into(),
                name: "n".into(),
                args_json
            }),
            Just(Event::Note { text: "n".into() }),
            Just(Event::Done {
                reason: DoneReason::Stop
            }),
        ]
    }

    proptest! {
        // INV-provider-2
        #[test]
        fn any_text_thinking_or_tool_event_counts_as_output(
            events in prop::collection::vec(any_event(), 0..12),
        ) {
            for e in &events {
                let says = matches!(
                    e,
                    Event::TextDelta { .. }
                        | Event::ThinkingDelta { .. }
                        | Event::ToolArgsDelta { .. }
                        | Event::ToolCall { .. }
                );
                prop_assert_eq!(e.is_output(), says);
            }
        }
    }
}
