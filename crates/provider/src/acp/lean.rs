//! The lean `session/new` for one-shot requests to Claude Code: no preset prompt, no tools, no MCP.

use serde_json::{Value, json};

use crate::types::Request;

const PROMPT: &str = "You are answering a single one-shot text request. Follow the instructions in the message, reply with only the requested text, use no tools and add nothing else.";

/// The `_meta` for `session/new` when `req` is a background text request to
/// the `claude` agent (no conversation, no host, no tools); `None` otherwise.
pub(super) fn meta(kind: &str, req: &Request) -> Option<Value> {
    if kind != "claude" || req.session.is_some() || req.host.is_some() || !req.tools.is_empty() {
        return None;
    }
    Some(json!({
        "systemPrompt": PROMPT,
        "disableBuiltInTools": true,
        "claudeCode": { "options": {
            "tools": [],
            "mcpServers": {},
            "strictMcpConfig": true,
        } },
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Tool;

    fn one_shot() -> Request {
        Request::ask("default", "title?")
    }

    #[test]
    fn a_one_shot_claude_request_gets_the_lean_meta() {
        let m = meta("claude", &one_shot()).unwrap();
        assert_eq!(m["systemPrompt"], PROMPT);
        assert_eq!(m["disableBuiltInTools"], true);
        assert_eq!(m["claudeCode"]["options"]["tools"], json!([]));
        assert_eq!(m["claudeCode"]["options"]["mcpServers"], json!({}));
        assert_eq!(m["claudeCode"]["options"]["strictMcpConfig"], true);
        assert!(m.get("settingSources").is_none());
    }

    #[test]
    fn each_missing_condition_gives_none() {
        let mut r = one_shot();
        r.session = Some("c1".into());
        assert!(meta("claude", &r).is_none());
        let mut r = one_shot();
        r.tools.push(Tool {
            name: "x".into(),
            description: String::new(),
            parameters: json!({}),
        });
        assert!(meta("claude", &r).is_none());
        let mut r = one_shot();
        r.host = Some(crate::HostLink::new().0);
        assert!(meta("claude", &r).is_none());
        for kind in ["codex", "gemini", "fake", ""] {
            assert!(meta(kind, &one_shot()).is_none(), "{kind}");
        }
    }
}
