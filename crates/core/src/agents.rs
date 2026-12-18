//! The external agents AnyBot knows how to start, with their default commands.

/// How many tokens AnyBot treats a model as able to read at once by default.
/// The collapse and summary thresholds for unknown API models and Claude
/// Code's own auto-compact threshold both use this baseline.
pub const CONTEXT_WINDOW: u64 = 128_000;

/// Context window (in tokens) for a known model name, falling back to
/// [`CONTEXT_WINDOW`] for unknown or local models so modern large-context
/// models are not summarized prematurely at 64K tokens.
pub fn model_context_window(model: &str) -> u64 {
    let m = model.to_ascii_lowercase();
    if m.contains("gemini-2")
        || m.contains("gemini-3")
        || m.contains("gemini-4")
        || m.contains("gpt-4.1")
    {
        1_000_000
    } else if m.contains("gpt-5") || m.contains("gpt-6") {
        400_000
    } else if m.contains("grok-4") {
        256_000
    } else if m.contains("claude-3-5")
        || m.contains("claude-3.5")
        || m.contains("claude-3-7")
        || m.contains("claude-3.7")
        || m.contains("claude-4")
        || m.contains("claude-opus")
        || m.contains("claude-sonnet")
        || m.contains("claude-haiku-4")
        || m.starts_with("o1")
        || m.starts_with("o3")
        || m.starts_with("o4")
    {
        200_000
    } else {
        CONTEXT_WINDOW
    }
}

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

    #[test]
    fn model_context_window_scales_known_models_and_keeps_default_baseline() {
        assert_eq!(model_context_window("claude-4.6-sonnet"), 200_000);
        assert_eq!(model_context_window("claude-opus-4-7"), 200_000);
        assert_eq!(
            model_context_window("grok-4.20-0309-non-reasoning"),
            256_000
        );
        assert_eq!(model_context_window("gpt-5.4-high"), 400_000);
        assert_eq!(model_context_window("gemini-3.1-pro"), 1_000_000);
        assert_eq!(model_context_window("gpt-4.1"), 1_000_000);
        assert_eq!(model_context_window("husky"), CONTEXT_WINDOW);
        assert_eq!(model_context_window("fake"), CONTEXT_WINDOW);
    }
}
