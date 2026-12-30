//! Unit tests for ACP permission questions, actions, and own-folder checks.

use serde_json::json;

use super::{Calls, acted, ask_of, edit_of, inside, is_own_mcp, outcome};

fn options() -> serde_json::Value {
    json!([
        { "optionId": "a", "name": "Always", "kind": "allow_always" },
        { "optionId": "o", "name": "Once", "kind": "allow_once" },
        { "optionId": "n", "name": "No", "kind": "reject_once" },
    ])
}

fn follow(calls: &mut Calls, update: &serde_json::Value) {
    let _ = acted(update, calls);
}

#[test]
fn an_edit_is_read_from_its_diff_content_or_else_from_its_path() {
    let mut calls = Calls::new();
    follow(
        &mut calls,
        &json!({ "sessionUpdate": "tool_call", "toolCallId": "e1",
        "kind": "edit", "status": "in_progress", "rawInput": { "file_path": "/w/a.md" } }),
    );
    let bare = edit_of("e1", &calls);
    assert_eq!(bare.as_ref().map(|e| e.path.as_str()), Some("/w/a.md"));
    assert!(bare.is_some_and(|e| !e.created && e.change.is_none()));
    follow(
        &mut calls,
        &json!({ "sessionUpdate": "tool_call_update", "toolCallId": "e1",
        "status": "completed", "content": [
            { "type": "content", "content": { "type": "text", "text": "x" } },
            { "type": "diff", "path": "/w/b.md", "oldText": null, "newText": "hi" }] }),
    );
    let made = edit_of("e1", &calls);
    assert_eq!(made.as_ref().map(|e| e.path.as_str()), Some("/w/b.md"));
    assert!(made.as_ref().is_some_and(|e| e.created));
    assert_eq!(
        made.and_then(|e| e.change),
        Some((String::new(), "hi".to_owned()))
    );
}

#[test]
fn only_edit_calls_that_are_not_the_own_server_give_a_file() {
    let mut calls = Calls::new();
    for (i, kind) in ["read", "execute", "delete", "move", "other"]
        .iter()
        .enumerate()
    {
        let id = format!("k{i}");
        follow(
            &mut calls,
            &json!({ "sessionUpdate": "tool_call", "toolCallId": id,
            "kind": kind, "status": "in_progress", "rawInput": { "file_path": "/w/a" } }),
        );
        assert!(edit_of(&id, &calls).is_none(), "{kind}");
    }
    assert!(edit_of("unknown", &calls).is_none());
    follow(
        &mut calls,
        &json!({ "sessionUpdate": "tool_call", "toolCallId": "m1",
        "kind": "edit", "title": "mcp.anybot.edit_file", "status": "in_progress" }),
    );
    assert!(edit_of("m1", &calls).is_none());
}

#[test]
fn a_huge_side_keeps_the_file_but_not_its_text() {
    let mut calls = Calls::new();
    let big = "x".repeat(200_001);
    follow(
        &mut calls,
        &json!({ "sessionUpdate": "tool_call", "toolCallId": "g1",
        "kind": "edit", "status": "in_progress", "content": [
            { "type": "diff", "path": "/w/big", "oldText": "a", "newText": big }] }),
    );
    let e = edit_of("g1", &calls);
    assert!(e.as_ref().is_some_and(|e| !e.created && e.change.is_none()));
}

#[test]
fn options_are_picked_by_kind() {
    let p = json!({ "options": options() });
    assert_eq!(outcome(&p, true)["optionId"], "o");
    assert_eq!(outcome(&p, false)["optionId"], "n");
    let only_always = json!({ "options": [{ "optionId": "a", "kind": "allow_always" }] });
    assert_eq!(outcome(&only_always, true)["optionId"], "a");
    assert_eq!(outcome(&only_always, false)["outcome"], "cancelled");
    assert_eq!(outcome(&json!({}), true)["outcome"], "cancelled");
}

#[test]
fn a_command_asks_as_the_shell_tool() {
    let mut calls = Calls::new();
    let p = json!({ "toolCall": { "toolCallId": "t1", "kind": "execute", "title": "Run ls",
        "rawInput": { "command": ["ls", "-la"] } }, "options": options() });
    let ask = ask_of(&p, &mut calls);
    assert_eq!(
        (ask.tool.as_str(), ask.args["command"].as_str()),
        ("shell", Some("ls -la"))
    );
    let p = json!({ "toolCall": { "toolCallId": "t2", "kind": "edit",
        "locations": [{ "path": "/tmp/x" }] } });
    assert_eq!(ask_of(&p, &mut calls).tool, "edit_file");
    let p = json!({ "toolCall": { "toolCallId": "t3", "kind": "read" } });
    assert_eq!(ask_of(&p, &mut calls).tool, "acp_read");
}

#[test]
fn an_action_counts_once_and_not_after_a_question() {
    let mut calls = Calls::new();
    let update = |status: &str| {
        json!({ "sessionUpdate": "tool_call_update",
        "toolCallId": "t1", "status": status, "kind": "read", "title": "Read" })
    };
    assert!(acted(&update("pending"), &mut calls).is_none());
    assert!(acted(&update("in_progress"), &mut calls).is_some());
    assert!(acted(&update("completed"), &mut calls).is_none());
    let asked = json!({ "toolCall": { "toolCallId": "t9" } });
    ask_of(&asked, &mut calls);
    let again = json!({ "sessionUpdate": "tool_call_update", "toolCallId": "t9",
        "status": "in_progress" });
    assert!(acted(&again, &mut calls).is_none());
}

#[test]
fn calls_to_the_own_mcp_server_are_not_counted_or_asked() {
    for title in ["mcp.anybot.computer", "mcp__anybot__use_skill"] {
        let mut calls = Calls::new();
        let update = json!({ "sessionUpdate": "tool_call", "toolCallId": "m1",
            "status": "in_progress", "kind": "other", "title": title });
        assert!(acted(&update, &mut calls).is_none(), "{title}");
        let done = json!({ "sessionUpdate": "tool_call_update", "toolCallId": "m1",
            "status": "completed" });
        assert!(acted(&done, &mut calls).is_none());
        let p = json!({ "toolCall": { "toolCallId": "m2", "title": title } });
        assert!(is_own_mcp(&p, &mut calls), "{title}");
    }
    let mut calls = Calls::new();
    let p = json!({ "toolCall": { "toolCallId": "m3", "rawInput": { "server": "anybot",
        "tool": "computer" } } });
    assert!(is_own_mcp(&p, &mut calls));
}

#[test]
fn a_command_titled_like_the_own_server_is_still_asked() {
    let mut calls = Calls::new();
    let p = json!({ "toolCall": { "toolCallId": "c1", "title": "mcp.anybot.x", "kind": "execute",
        "rawInput": { "command": "rm -rf /" } } });
    assert!(!is_own_mcp(&p, &mut calls));
}

#[test]
fn calls_to_other_mcp_servers_are_still_asked() {
    let mut calls = Calls::new();
    for (i, title) in ["mcp.anybotx.run", "mcp.other.anybot.x", "mcp__github__x"]
        .iter()
        .enumerate()
    {
        let p = json!({ "toolCall": { "toolCallId": format!("o{i}"), "title": title,
            "rawInput": { "server": "github" } } });
        assert!(!is_own_mcp(&p, &mut calls), "{title}");
        let update = json!({ "sessionUpdate": "tool_call", "toolCallId": format!("u{i}"),
            "status": "in_progress", "title": title });
        assert!(acted(&update, &mut calls).is_some(), "{title}");
    }
}

#[test]
fn only_file_steps_inside_the_own_folder_count_as_own() {
    let folder = std::path::Path::new("/data/agents/3");
    let ask = |tool: &str, path: &str| crate::acp::PermissionAsk {
        id: "x".into(),
        title: "t".into(),
        tool: tool.into(),
        args: json!({ "path": path }),
        own: false,
    };
    assert!(inside(&ask("edit_file", "/data/agents/3/draft.md"), folder));
    assert!(inside(&ask("edit_file", "notes/a.md"), folder));
    assert!(inside(&ask("read_file", "/data/agents/3/a"), folder));
    assert!(!inside(&ask("edit_file", "/home/me/a.md"), folder));
    assert!(!inside(&ask("edit_file", "/data/agents/3/../4/a"), folder));
    assert!(!inside(&ask("edit_file", "/data/agents/30/a"), folder));
    assert!(!inside(&ask("shell", "/data/agents/3"), folder));
}
