//! The external agents AnyBot knows how to start, with their default commands.

/// How many tokens AnyBot treats a model as able to read at once by default.
/// The collapse and summary thresholds for unknown API models and Claude
/// Code's own auto-compact threshold both use this baseline.
pub const CONTEXT_WINDOW: u64 = 128_000;

/// How many tokens a known model really reads at most, as its maker says
/// (looked up 2026-12-26); [`CONTEXT_WINDOW`] for unknown or local models.
/// When a conversation is tidied is [`model_tidy_window`]'s matter.
pub fn model_context_window(model: &str) -> u64 {
    let m = model.to_ascii_lowercase();
    let version = version_of(&m);
    let small = ["mini", "nano", "codex"].iter().any(|w| m.contains(w));
    let grok_million = m.contains("grok-4") && matches!(version, Some((4, 3 | 20)));
    if grok_million || (m.contains("claude") && version >= Some((4, 6))) {
        1_000_000
    } else if m.contains("grok-4") && matches!(version, Some((4, 5..=7))) {
        500_000
    } else if m.contains("gpt-6") || (m.contains("gpt-5") && !small && version >= Some((5, 4))) {
        1_050_000
    } else {
        model_tidy_window(model)
    }
}

/// The first version number in a model's name: `claude-sonnet-4-6` and
/// `claude-4.6-sonnet` are both 4.6. Dates (three digits or more) are none.
fn version_of(model: &str) -> Option<(u32, u32)> {
    let parts: Vec<&str> = model.split(|c: char| !c.is_ascii_alphanumeric()).collect();
    let number = |p: &&str| (p.len() <= 2).then(|| p.parse::<u32>().ok()).flatten();
    let at = parts.iter().position(|p| number(p).is_some())?;
    let minor = parts.get(at + 1).and_then(number).unwrap_or(0);
    Some((number(&parts[at])?, minor))
}

/// The length the collapse and summary thresholds are percents of. A model
/// that reads far more than this is still tidied here: every message sends
/// the whole conversation again, so a longer one costs more and is slower.
/// Never above [`model_context_window`].
pub fn model_tidy_window(model: &str) -> u64 {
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
    fn a_known_models_window_is_the_one_its_maker_gives() {
        for (name, window) in [
            ("claude-sonnet-5-6", 1_000_000),
            ("claude-sonnet-4-6", 1_000_000),
            ("claude-4.6-sonnet", 1_000_000),
            ("anthropic/claude-opus-4.7", 1_000_000),
            ("claude-haiku-5-5", 1_000_000),
            ("claude-sonnet-4-5-20250929", 200_000),
            ("claude-sonnet-4-20250514", 200_000),
            ("claude-3-5-sonnet-20241022", 200_000),
            ("grok-4.20-0309-non-reasoning", 1_000_000),
            ("grok-4.5", 500_000),
            ("grok-4-0709", 256_000),
            ("gpt-6-luna", 1_050_000),
            ("gpt-5.4-high", 1_050_000),
            ("gpt-5.4-mini", 400_000),
            ("gpt-5", 400_000),
            ("gemini-3.1-pro", 1_000_000),
            ("gpt-4.1", 1_000_000),
            ("husky", CONTEXT_WINDOW),
            ("fake", CONTEXT_WINDOW),
        ] {
            assert_eq!(model_context_window(name), window, "{name}");
            assert!(model_tidy_window(name) <= window, "{name}");
        }
    }

    #[test]
    fn a_larger_window_does_not_move_when_a_conversation_is_tidied() {
        for (name, tidy) in [
            ("claude-sonnet-5-6", 200_000),
            ("claude-opus-4-7", 200_000),
            ("grok-4.20-0309-non-reasoning", 256_000),
            ("gpt-5.4-high", 400_000),
            ("husky", CONTEXT_WINDOW),
        ] {
            assert_eq!(model_tidy_window(name), tidy, "{name}");
        }
    }
}
