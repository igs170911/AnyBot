//! One running agent program and its session.

use std::path::PathBuf;

use super::wire::Peer;
use super::{client, handshake, mcp, permission};

/// A running program with its session.
pub(crate) struct Live {
    pub peer: Peer,
    pub session_id: String,
    pub models: Vec<String>,
    pub model: Option<String>,
    /// Config option id that picks the model, if the agent uses one.
    pub model_option: Option<String>,
    /// The first prompt (instructions, earlier talk) has been sent, or the
    /// agent took back a session that remembers it.
    pub primed: bool,
    /// Whether the agent can take this session back after a stop.
    pub caps: handshake::Caps,
    /// The agent's working folder for this conversation (made empty for it).
    pub cwd: PathBuf,
    /// When it last finished something; for the idle reaper.
    pub last: tokio::time::Instant,
    /// The agent's tool calls of this session (what the loop was told of).
    pub calls: permission::Calls,
    /// AnyBot's tools offered to the agent, if the session was opened with them.
    pub mcp: Option<mcp::McpServer>,
    /// Names of the tools the Bot may use this turn (what `fs/*` and
    /// `terminal/*` are done with).
    pub offered: Vec<String>,
    /// Names (sorted) of AnyBot's tools listed over MCP when the session
    /// started: agents read the list once, so a change needs a new session.
    pub listed: Vec<String>,
    /// Names (sorted) the agent was last told of in the prompt.
    pub told: Vec<String>,
    /// Commands run for the agent's `terminal/*` requests.
    pub terminals: client::Terminals,
    /// The agent used `fs/*` or `terminal/*`: it takes what we offered.
    pub client_used: bool,
    /// The person was told this agent's sandbox does not start here.
    pub sandbox_told: bool,
    /// The agent's own sandbox keeps what it does unasked inside its working
    /// folder (`modes::confines`, and the sandbox starts here).
    pub confined: bool,
    /// The agent works in the Bot's work folder (`Request::cwd`), which is
    /// the person's, not a folder AnyBot made for the agent alone.
    pub in_work: bool,
}

impl Live {
    /// The session `started` works in `cwd`, with nothing lent to it yet.
    pub fn new(started: handshake::Started, cwd: PathBuf) -> Self {
        Self {
            peer: started.peer,
            session_id: started.session_id,
            models: started.probe.models,
            model: started.probe.current_model,
            model_option: started.probe.model_option,
            primed: started.resumed,
            caps: started.caps,
            cwd,
            last: tokio::time::Instant::now(),
            calls: permission::Calls::new(),
            mcp: None,
            offered: Vec::new(),
            listed: Vec::new(),
            told: Vec::new(),
            terminals: client::Terminals::new(),
            client_used: false,
            sandbox_told: false,
            confined: false,
            in_work: false,
        }
    }

    /// What the next turn needs to take this session back.
    pub fn parked(&self) -> handshake::Parked {
        handshake::Parked {
            session_id: self.session_id.clone(),
            models: self.models.clone(),
            model: self.model.clone(),
            model_option: self.model_option.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::time::Duration;

    use super::*;
    use crate::acp::AgentSpec;

    /// Answers `initialize` and `session/new`, in that order.
    const AGENT: &str = r#"read -r line; echo '{"jsonrpc":"2.0","id":1,"result":{"agentCapabilities":{"promptCapabilities":{"image":true}}}}'
read -r line; echo '{"jsonrpc":"2.0","id":2,"result":{"sessionId":"s-1","models":{"availableModels":[{"modelId":"m1"}],"currentModelId":"m1"}}}'
read -r line
"#;

    #[tokio::test]
    async fn a_new_session_was_told_nothing_and_is_parked_with_its_model() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/tmp/provider-live")
            .join(std::process::id().to_string());
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("agent.sh");
        std::fs::write(&file, AGENT).unwrap();
        let spec = AgentSpec {
            key: "t".into(),
            name: "Test".into(),
            command: format!("/bin/sh {}", file.display()),
            login: String::new(),
            kind: "fake".into(),
        };
        let started = handshake::start(&spec, &dir, Duration::from_secs(5)).await;
        let Ok(started) = started else {
            panic!("it did not start");
        };
        let mut live = Live::new(started, dir.clone());
        assert!(!live.primed && live.told.is_empty() && live.mcp.is_none());
        assert!(live.caps.image);
        assert_eq!(live.cwd, dir);
        let parked = live.parked();
        assert_eq!(parked.session_id, "s-1");
        assert_eq!(parked.model.as_deref(), Some("m1"));
        live.peer.kill().await;
    }
}
