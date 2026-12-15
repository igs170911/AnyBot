//! Extra environment variables an agent kind is started with.

use anybot_core::CONTEXT_WINDOW;

/// Variables to add when starting an agent of `kind`. Claude Code compacts its
/// own session once it grows past `CLAUDE_CODE_AUTO_COMPACT_WINDOW` tokens, so
/// it gets the same window AnyBot uses for API models.
pub(super) fn for_kind(kind: &str) -> Vec<(&'static str, String)> {
    match kind {
        "claude" => vec![(
            "CLAUDE_CODE_AUTO_COMPACT_WINDOW",
            CONTEXT_WINDOW.to_string(),
        )],
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_claude_gets_the_compact_window() {
        assert_eq!(
            for_kind("claude"),
            vec![("CLAUDE_CODE_AUTO_COMPACT_WINDOW", "128000".to_string())]
        );
        for k in ["codex", "gemini", "cursor", "opencode", "grok", ""] {
            assert!(for_kind(k).is_empty(), "{k}");
        }
    }
}
