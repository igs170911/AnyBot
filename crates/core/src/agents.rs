//! The external agents AnyBot knows how to start, with their default commands.

/// How many tokens AnyBot treats a model as able to read at once. The
/// collapse and summary thresholds for API models and Claude Code's own
/// auto-compact threshold both use this one number.
pub const CONTEXT_WINDOW: u64 = 128_000;

/// One kind of external agent (a CLI that speaks the Agent Client Protocol).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AgentKind {
    /// Short id stored in the database, e.g. `claude`.
    pub id: &'static str,
    /// Name shown to the user.
    pub name: &'static str,
    /// The command line that starts it, used when the user did not change it.
    pub command: &'static str,
    /// The agent's own program (not the adapter in `command`), looked up on the host to tell whether it is installed.
    pub program: &'static str,
    /// What to run on the host to sign in.
    pub login: &'static str,
    /// The first start downloads an adapter.
    pub downloads: bool,
    /// A local command that makes the agent report the subscription's
    /// remaining allowance without calling the model; `None` when it has none.
    pub usage_command: Option<&'static str>,
}

/// All known kinds, in the order the cards are shown.
pub const AGENTS: &[AgentKind] = &[
    AgentKind {
        id: "claude",
        name: "Claude Code",
        command: "npx -y @agentclientprotocol/claude-agent-acp@0.113.0",
        program: "claude",
        login: "claude auth login",
        downloads: true,
        usage_command: Some("/usage"),
    },
    AgentKind {
        id: "codex",
        name: "Codex",
        command: "npx -y @agentclientprotocol/codex-acp@2.12.1",
        program: "codex",
        login: "codex login",
        downloads: true,
        usage_command: Some("/status"),
    },
    AgentKind {
        id: "gemini",
        name: "Gemini CLI",
        command: "gemini --acp",
        program: "gemini",
        login: "gemini",
        downloads: false,
        usage_command: None,
    },
    AgentKind {
        id: "cursor",
        name: "Cursor",
        command: "cursor-agent acp",
        program: "cursor-agent",
        login: "cursor-agent login",
        downloads: false,
        usage_command: None,
    },
    AgentKind {
        id: "opencode",
        name: "OpenCode",
        command: "opencode acp",
        program: "opencode",
        login: "opencode auth login",
        downloads: false,
        usage_command: None,
    },
    AgentKind {
        id: "grok",
        name: "Grok Build",
        command: "grok agent stdio",
        program: "grok",
        login: "grok login",
        downloads: false,
        usage_command: None,
    },
];

/// The kind with this id.
pub fn agent_kind(id: &str) -> Option<&'static AgentKind> {
    AGENTS.iter().find(|a| a.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn six_kinds_with_unique_ids_and_commands() {
        assert_eq!(AGENTS.len(), 6);
        for (i, a) in AGENTS.iter().enumerate() {
            assert!(!a.command.trim().is_empty() && !a.login.is_empty());
            assert!(AGENTS[i + 1..].iter().all(|b| b.id != a.id));
        }
        assert_eq!(
            agent_kind("gemini").map(|a| a.command),
            Some("gemini --acp")
        );
        assert_eq!(agent_kind("nope"), None);
    }

    #[test]
    fn only_claude_and_codex_can_report_their_allowance() {
        let with: Vec<_> = AGENTS
            .iter()
            .filter_map(|a| a.usage_command.map(|c| (a.id, c)))
            .collect();
        assert_eq!(with, [("claude", "/usage"), ("codex", "/status")]);
    }
}
