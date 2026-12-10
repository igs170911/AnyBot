//! Property tests for the fixed HTTP-error reading bugs (#689).

use super::http_failure;
use proptest::prelude::*;
use serde_json::json;

fn response(status: u16, body: &serde_json::Value) -> reqwest::Response {
    reqwest::Response::from(
        http::Response::builder()
            .status(status)
            .body(body.to_string())
            .unwrap_or_default(),
    )
}

fn run(status: u16, body: &serde_json::Value) -> super::Failure {
    tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(http_failure(response(status, body)))
}

fn spelling() -> impl Strategy<Value = &'static str> {
    prop_oneof![
        Just("reasoning_effort"),
        Just("reasoningEffort"),
        Just("REASONING_EFFORT"),
        Just("ReasoningEffort"),
    ]
}

proptest! {
    // bug: f37ccf58
    #[test]
    fn a_400_naming_the_thinking_parameter_is_read_in_either_error_shape(
        status in prop_oneof![Just(400u16), Just(422u16)],
        pre in "[a-z ]{0,15}", word in spelling(), post in "[a-z ]{0,15}",
        shape in 0u8..2,
    ) {
        let words = format!("{pre}{word}{post}");
        let body = if shape == 0 {
            // OpenAI: {"error":{"message":…}}
            json!({ "error": { "message": words } })
        } else {
            // xAI: the words are the error string itself
            json!({ "code": "x", "error": words })
        };
        let f = run(status, &body);
        prop_assert!(f.names_reasoning, "{body}");
    }

    // bug: f37ccf58
    #[test]
    fn an_error_that_names_something_else_does_not_drop_thinking(
        said in "[a-z ]{0,30}", shape in 0u8..2,
    ) {
        prop_assume!(!said.to_lowercase().contains("reasoning"));
        let body = if shape == 0 { json!({ "error": { "message": said } }) } else { json!({ "error": said }) };
        prop_assert!(!run(400, &body).names_reasoning);
    }
}
