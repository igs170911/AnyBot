//! Property tests for the fixed permission-question bugs (#689).

use super::{Calls, acted, inside, is_internal, is_own_mcp};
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

    // bug: claude-agent-acp 0.113.0 titles its own-server calls "anybot: <tool>"
    #[test]
    fn a_call_is_the_own_server_by_its_real_tool_name(
        tool in "[a-z_]{1,10}",
        label in "[a-z ]{1,12}",
    ) {
        let update = json!({ "sessionUpdate": "tool_call", "toolCallId": "c1", "kind": "other",
            "status": "in_progress", "title": format!("anybot: {label}"),
            "_meta": { "claudeCode": { "toolName": format!("mcp__anybot__{tool}") } } });
        prop_assert!(acted(&update, &mut Calls::new()).is_none());
    }

    #[test]
    fn a_name_that_is_not_the_own_server_is_a_step(
        name in "[A-Za-z_]{1,12}",
        server in "[b-z]{1,6}",
        title in "[a-z ]{1,12}",
        with_command in any::<bool>(),
    ) {
        let mut update = json!({ "sessionUpdate": "tool_call", "toolCallId": "c1", "kind": "other",
            "status": "in_progress", "title": title,
            "_meta": { "claudeCode": { "toolName": format!("mcp__{server}__{name}") } } });
        if with_command {
            update["rawInput"] = json!({ "command": "ls" });
        }
        prop_assert!(acted(&update, &mut Calls::new()).is_some());
    }
}

#[test]
fn a_tool_search_made_unasked_is_internal_but_not_with_a_command() {
    let call = |id: &str, raw: serde_json::Value| {
        json!({ "sessionUpdate": "tool_call", "toolCallId": id, "kind": "other",
        "status": "in_progress", "title": "ToolSearch", "rawInput": raw,
        "_meta": { "claudeCode": { "toolName": "ToolSearch" } } })
    };
    let mut calls = Calls::new();
    assert!(acted(&call("a", json!({ "query": "x" })), &mut calls).is_some());
    assert!(is_internal("a", &calls, "claude"));
    assert!(!is_internal("a", &calls, "codex"));
    let _ = acted(&call("b", json!({ "command": "ls" })), &mut calls);
    assert!(!is_internal("b", &calls, "claude"));
}

#[cfg(unix)]
proptest! {
    #[test]
    fn symlinks_pointing_outside_the_folder_are_never_inside(
        link_name in "[a-z]{1,8}",
        file_name in "[a-z]{1,8}\\.txt",
        tool in prop_oneof![Just("read_file"), Just("edit_file")],
        absolute in any::<bool>(),
    ) {
        use std::os::unix::fs::symlink;
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/tmp")
            .join(format!("acp-perm-{}-{link_name}", std::process::id()));
        let folder = root.join("own");
        let outside = root.join("outside");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        let target = outside.join(&file_name);
        std::fs::write(&target, "secret").unwrap();
        symlink(&outside, folder.join(&link_name)).unwrap();
        symlink(outside.join("missing.txt"), folder.join("broken")).unwrap();

        let rel = format!("{link_name}/{file_name}");
        let arg = if absolute {
            folder.join(&rel).display().to_string()
        } else {
            rel
        };
        let ask = |p: String| crate::acp::PermissionAsk {
            id: "s".into(),
            title: "t".into(),
            tool: tool.into(),
            args: json!({ "path": p }),
            own: false,
        };
        let escaped = inside(&ask(arg), &folder);
        let broken = inside(&ask("broken".into()), &folder);
        let inner_dir = folder.join("sub");
        std::fs::create_dir_all(&inner_dir).unwrap();
        symlink(&inner_dir, folder.join("inner_link")).unwrap();
        let internal = inside(&ask(format!("inner_link/{file_name}")), &folder);
        let _ = std::fs::remove_dir_all(&root);
        prop_assert!(!escaped, "symlink into outside must not be inside");
        prop_assert!(!broken, "broken symlink to outside must not be inside");
        prop_assert!(internal, "symlink staying inside folder remains inside");
    }
}
