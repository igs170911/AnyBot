//! Property tests for the fixed permission-question bugs (#689).

use super::{Calls, is_own_mcp};
use proptest::prelude::*;
use serde_json::json;

proptest! {
    // bug: f3517ad4
    #[test]
    fn a_call_that_carries_a_command_or_path_is_never_let_through_on_its_title(
        prefix in prop_oneof![Just("mcp.anybot."), Just("mcp__anybot__")],
        tool in "[a-z_]{1,10}",
        key in prop_oneof![Just("command"), Just("cmd"), Just("path"), Just("file_path"), Just("filePath"), Just("filename")],
        value in "[a-z/ .-]{1,20}",
        by_server in any::<bool>(),
    ) {
        let mut raw = json!({ key: value });
        if by_server {
            raw["server"] = json!("anybot");
        }
        let p = json!({ "toolCall": { "toolCallId": "c1", "title": format!("{prefix}{tool}"), "kind": "execute", "rawInput": raw } });
        let mut calls = Calls::new();
        prop_assert!(!is_own_mcp(&p, &mut calls));
    }

    // bug: f3517ad4
    #[test]
    fn a_plain_call_to_the_own_server_is_still_recognised(
        prefix in prop_oneof![Just("mcp.anybot."), Just("mcp__anybot__")],
        tool in "[a-z_]{1,10}",
    ) {
        let p = json!({ "toolCall": { "toolCallId": "c1", "title": format!("{prefix}{tool}"), "kind": "other" } });
        let mut calls = Calls::new();
        prop_assert!(is_own_mcp(&p, &mut calls));
    }
}
