//! Tests of turning calls into actions.

use serde_json::json;

use super::*;

fn at() -> Where<'static> {
    Where {
        home: Path::new("/h/u"),
        work: Path::new("/h/u/AnyBot/B"),
        own: Path::new("/h/u/.local/share/anybot"),
    }
}

fn kinds(e: &Extracted) -> Vec<(&str, &str, &str, bool)> {
    e.actions
        .iter()
        .map(|a| (a.category, a.action, a.target.as_str(), a.block_only))
        .collect()
}

#[test]
fn file_tools_name_a_real_path() {
    let e = extract(
        "read_file",
        Some("files"),
        &json!({"path": "~/.ssh/id_rsa"}),
        &at(),
    );
    assert_eq!(kinds(&e), [("file", "read", "/h/u/.ssh/id_rsa", false)]);
    let e = extract(
        "edit_file",
        Some("files"),
        &json!({"path": "a/../b.txt"}),
        &at(),
    );
    assert_eq!(kinds(&e), [("file", "write", "/h/u/AnyBot/B/b.txt", false)]);
    let e = extract("list_dir", Some("files"), &json!({}), &at());
    assert_eq!(kinds(&e), [("file", "read", "/h/u/AnyBot/B", false)]);
    let e = extract(
        "send_file",
        Some("files"),
        &json!({"path": "~/.ssh/id_rsa"}),
        &at(),
    );
    assert_eq!(kinds(&e), [("file", "read", "/h/u/.ssh/id_rsa", false)]);
}

// FR-gate-9
#[test]
fn a_command_also_names_the_files_in_it() {
    let e = extract(
        "shell",
        Some("files"),
        &json!({"command": "cat ~/.ssh/id_rsa | wc -l"}),
        &at(),
    );
    let got = kinds(&e);
    assert!(got.contains(&("command", "run", "cat ~/.ssh/id_rsa", false)));
    assert!(got.contains(&("file", "read", "/h/u/.ssh/id_rsa", false)));
    assert!(got.contains(&("command", "run", "wc -l", false)));
    assert!(e.unreadable.is_none());
}

#[test]
fn words_that_may_be_files_only_count_for_blocking() {
    let e = extract(
        "shell",
        None,
        &json!({"command": "git commit -m fix"}),
        &at(),
    );
    let got = kinds(&e);
    assert!(got.contains(&("file", "read", "/h/u/AnyBot/B/commit", true)));
    assert!(got.contains(&("file", "read", "/h/u/AnyBot/B/fix", true)));
}

#[test]
fn removing_and_redirecting_are_delete_and_write() {
    let e = extract(
        "shell",
        None,
        &json!({"command": "rm -fr /usr/share/x > out.log"}),
        &at(),
    );
    let got = kinds(&e);
    assert!(got.contains(&("file", "delete", "/usr/share/x", false)));
    assert!(got.contains(&("file", "write", "/h/u/AnyBot/B/out.log", false)));
}

#[test]
fn other_tools_by_category_name_and_machine() {
    let e = extract(
        "open",
        Some("browser"),
        &json!({"url": "https://Shop.example.com:8443/x", "action": "click", "text": "Pay Now"}),
        &at(),
    );
    assert_eq!(e.actions[0].target, "shop.example.com");
    assert_eq!(
        (e.actions[0].action, e.actions[0].text.as_str()),
        ("click", "pay now")
    );
    // the screen tool judges its own actions once it has looked: its call is deferred
    let e = extract(
        "see",
        Some("screen"),
        &json!({"action": "click", "id": 2}),
        &at(),
    );
    assert!(e.deferred && e.actions.is_empty());
    let own = json!({"judged": true, "app": "Terminal", "text": "Save", "title": "Docs"});
    let e = extract("see", Some("screen"), &own, &at());
    assert_eq!(kinds(&e), [("screen", "operate", "terminal", false)]);
    assert_eq!(
        (e.actions[0].text.as_str(), e.actions[0].title.as_str()),
        ("save", "docs")
    );
    let e = extract(
        "mcp__github__create_issue",
        None,
        &json!({"machine": "m2"}),
        &at(),
    );
    assert_eq!(kinds(&e), [("mcp", "call", "github/create_issue", false)]);
    assert_eq!(e.machine, "m2");
    let e = extract("vault_list", None, &json!({}), &at());
    assert_eq!(kinds(&e), [("secret", "list", "*", false)]);
    let e = extract("vault_list", None, &json!({"kind": "card"}), &at());
    assert_eq!(kinds(&e), [("secret", "list", "card", false)]);
    let e = extract("now", None, &json!({}), &at());
    assert_eq!(
        (kinds(&e), e.machine.as_str()),
        (vec![("tool", "run", "now", false)], "host")
    );
}

#[test]
fn an_empty_command_is_unreadable() {
    let e = extract("shell", None, &json!({"command": "  "}), &at());
    assert_eq!(e.unreadable, Some("empty"));
}

#[test]
fn every_browser_action_counts_as_one_of_the_rule_actions() {
    let a = |action: &str| {
        let e = extract(
            "browser",
            Some("browser"),
            &json!({"action": action, "url": "https://a.com"}),
            &at(),
        );
        e.actions.iter().find(|a| !a.block_only).unwrap().action
    };
    for (given, rule) in [
        ("open", "open"),
        ("back", "open"),
        ("screenshot", "read"),
        ("hover", "read"),
        ("click", "click"),
        ("dialog", "click"),
        ("press", "type"),
        ("select", "type"),
        ("upload", "upload"),
        ("download", "download"),
        ("eval", "eval"),
        ("submit", "submit"),
    ] {
        assert_eq!(a(given), rule, "{given}");
    }
}

#[test]
fn only_a_read_only_mcp_tool_is_quiet() {
    let quiet = |category| {
        let e = extract("mcp__gh__list", category, &json!({}), &at());
        e.actions[0].quiet
    };
    assert!(quiet(Some(anybot_tools::MCP_READ_ONLY)));
    assert!(!quiet(None));
}
