//! The agents' own bookkeeping tools: calls that touch nothing of the
//! person's (they load a tool description, list what is available, hand a
//! message to a helper), so making one without asking is no step to stop.

/// Tools of each kind of agent known to touch nothing of the person's.
/// Only calls recorded from a real agent are listed.
const INTERNAL: &[(&str, &[&str])] = &[
    (
        "claude",
        &[
            "ToolSearch",
            "ListMcpResourcesTool",
            "Skill",
            "ListAgents",
            "TaskStop",
            "SendMessage",
        ],
    ),
    // codex, gemini, cursor, opencode, grok: list them when a real tool_call is recorded
    ("codex", &[]),
    ("gemini", &[]),
    ("cursor", &[]),
    ("opencode", &[]),
    ("grok", &[]),
];

/// Whether a call made without asking is such a tool: the agent kind and the
/// real tool name are on the list, the ACP kind is `other`, and the input
/// carries no command and no path (`plain`).
pub(super) fn internal(agent: &str, tool_name: &str, kind: &str, plain: bool) -> bool {
    plain
        && kind == "other"
        && INTERNAL
            .iter()
            .any(|(a, names)| *a == agent && names.contains(&tool_name))
}

/// Whether what the agent does unasked counts as touching nothing of the
/// person's because of where it works: only in a folder AnyBot made for the
/// agent alone (`in_work` false), either because its own sandbox keeps it
/// there or because the file is inside it. In the Bot's work folder it is
/// the person's folder, so the rules judge it.
pub(super) const fn own_place(in_work: bool, confined: bool, inside: bool) -> bool {
    !in_work && (confined || inside)
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::{INTERNAL, internal, own_place};

    proptest! {
        // INV-acp-2
        #[test]
        fn in_the_work_folder_nothing_is_own_by_place(confined in any::<bool>(), inside in any::<bool>()) {
            prop_assert!(!own_place(true, confined, inside));
            prop_assert_eq!(own_place(false, confined, inside), confined || inside);
        }
    }

    #[test]
    fn the_claude_bookkeeping_tools_are_internal_and_the_rest_are_not() {
        assert!(internal("claude", "ToolSearch", "other", true));
        for no in [
            "Monitor",
            "ReadMcpResourceTool",
            "AskUserQuestion",
            "WebFetch",
            "mcp__x__y",
        ] {
            assert!(!internal("claude", no, "other", true), "{no}");
        }
        assert!(!internal("codex", "ToolSearch", "other", true));
    }

    proptest! {
        // INV-acp-1
        #[test]
        fn only_a_listed_name_of_a_listed_agent_with_plain_input_is_internal(
            agent in prop_oneof![Just("claude".to_owned()), "[a-z]{1,8}"],
            name in prop_oneof![Just("ToolSearch".to_owned()), Just("Skill".to_owned()), "[A-Za-z_]{1,12}", "mcp__[a-z]{1,5}__[a-z]{1,5}"],
            kind in prop_oneof![Just("other"), Just("read"), Just("execute"), Just("edit"), Just("fetch")],
            plain in any::<bool>(),
        ) {
            if internal(&agent, &name, kind, plain) {
                prop_assert!(plain);
                prop_assert_eq!(kind, "other");
                prop_assert!(!name.starts_with("mcp__"));
                prop_assert!(INTERNAL.iter().any(|(a, n)| *a == agent && n.contains(&name.as_str())));
            }
        }
    }
}
