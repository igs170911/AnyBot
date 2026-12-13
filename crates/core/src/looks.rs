//! Which tool calls only look (read, search, fetch, photograph) and change nothing: while a plan is
//! being written (/plan) and for the independent check of a goal, only these run. A fixed allow-list:
//! a tool or an action not named here is taken to act, so a new tool is refused until it is added.

use serde_json::Value;

/// Tools whose every call only looks.
const LOOK_TOOLS: &[&str] = &[
    "read_file",
    "list_dir",
    "search",
    "web_fetch",
    "web_search",
    "read_result",
    "activity_search",
    "recall",
    "now",
    "wait",
];

/// Tools that look with some actions and act with others; the looking actions of each.
const LOOK_ACTIONS: &[(&str, &[&str])] = &[
    (
        "browser",
        &[
            "open",
            "read",
            "screenshot",
            "tabs",
            "back",
            "scroll",
            "hover",
            "wait",
        ],
    ),
    (
        "computer",
        &["screenshot", "zoom", "scroll", "hover", "wait"],
    ),
    ("terminal", &["screen", "list"]),
    ("workflow", &["list", "show"]),
];

/// Tools a plan may use besides looking: reading a skill, asking the person, writing the plan into
/// the work notes, choosing the machine to look at.
const PLAN_TOOLS: &[&str] = &["use_skill", "ask_user", "work_notes", "use_machine"];

/// The tools that can look at all (for the check of a goal: the others are not offered).
pub fn can_look(name: &str) -> bool {
    LOOK_TOOLS.contains(&name) || name == "anybot" || LOOK_ACTIONS.iter().any(|(t, _)| *t == name)
}

/// What a call is for the step record: `observe` when it only looks, `act` when it may change something.
/// Bookkeeping calls such as `work_notes` count as `act`; the record says what the call does, not what it is worth.
pub fn step_kind(name: &str, args: &Value) -> &'static str {
    if only_looks(name, args) {
        "observe"
    } else {
        "act"
    }
}

/// Whether the call `name(args)` only looks.
pub fn only_looks(name: &str, args: &Value) -> bool {
    if LOOK_TOOLS.contains(&name) {
        return true;
    }
    if name == "anybot" {
        return args
            .get("method")
            .and_then(Value::as_str)
            .is_some_and(|m| m.eq_ignore_ascii_case("GET"));
    }
    let action = args
        .get("action")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_lowercase();
    LOOK_ACTIONS
        .iter()
        .find(|(t, _)| *t == name)
        .is_some_and(|(_, actions)| actions.contains(&action.as_str()))
}

/// Whether the call may run while a plan is being written: it looks, or it is one of the plan's own tools.
pub fn plan_allows(name: &str, args: &Value) -> bool {
    PLAN_TOOLS.contains(&name) || only_looks(name, args)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    // INV-step-2
    #[test]
    fn a_call_is_an_observation_when_it_only_looks_and_an_act_otherwise() {
        assert_eq!(step_kind("read_file", &json!({ "path": "a" })), "observe");
        assert_eq!(step_kind("edit_file", &json!({ "path": "a" })), "act");
        assert_eq!(step_kind("anybot", &json!({ "method": "GET" })), "observe");
        assert_eq!(step_kind("anybot", &json!({ "method": "POST" })), "act");
    }

    use super::*;

    #[test]
    fn reading_and_photographing_look_and_everything_that_acts_does_not() {
        let looks = [
            ("read_file", json!({ "path": "a" })),
            ("web_fetch", json!({ "url": "https://x" })),
            ("browser", json!({ "action": "screenshot" })),
            ("browser", json!({ "action": "open", "url": "https://x" })),
            ("computer", json!({ "action": "zoom" })),
            ("terminal", json!({ "action": "screen" })),
            ("anybot", json!({ "method": "get", "path": "/bots" })),
            ("workflow", json!({ "action": "show", "id": 1 })),
        ];
        for (name, args) in &looks {
            assert!(only_looks(name, args), "{name} {args}");
        }
        let acts = [
            ("edit_file", json!({ "path": "a" })),
            ("shell", json!({ "command": "ls" })),
            ("send_file", json!({})),
            ("browser", json!({ "action": "click", "id": 3 })),
            ("browser", json!({ "action": "eval" })),
            ("browser", json!({ "action": "download" })),
            ("computer", json!({ "action": "type", "text": "x" })),
            ("computer", json!({ "action": "batch" })),
            ("terminal", json!({ "action": "type" })),
            ("anybot", json!({ "method": "PUT", "path": "/bots/1" })),
            ("workflow", json!({ "action": "run" })),
            ("remember", json!({})),
            ("ask_bot", json!({})),
            ("mcp__x__y", json!({})),
            ("browser", json!({})),
        ];
        for (name, args) in &acts {
            assert!(!only_looks(name, args), "{name} {args}");
        }
    }

    #[test]
    fn a_plan_may_also_read_a_skill_ask_and_write_its_notes_but_not_act() {
        assert!(plan_allows("work_notes", &json!({ "notes": "- [ ] x" })));
        assert!(plan_allows("use_skill", &json!({ "name": "plan" })));
        assert!(plan_allows("ask_user", &json!({})));
        assert!(plan_allows("search", &json!({})));
        assert!(!plan_allows("edit_file", &json!({})));
        assert!(!plan_allows("hand_over_computer", &json!({})));
    }

    #[test]
    fn only_tools_that_can_look_are_offered_to_the_check() {
        assert!(can_look("browser") && can_look("anybot") && can_look("read_file"));
        assert!(!can_look("edit_file") && !can_look("work_notes") && !can_look("shell"));
    }
}
