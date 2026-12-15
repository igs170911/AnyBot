//! One-shot requests to the `claude` agent start a lean session; the others do not.

use std::path::Path;
use std::time::Duration;

use anybot_provider::{Acp, AcpPool, AgentSpec, Event, Message, Request, Role, Timeouts};

async fn meta_seen(name: &str, session: Option<&str>) -> String {
    let spec = AgentSpec {
        key: format!("lean-{name}"),
        name: "Claude".into(),
        command: format!("{} metareport", env!("CARGO_BIN_EXE_fake_acp_agent")),
        login: "fake login".into(),
        kind: "claude".into(),
    };
    let t = Timeouts {
        connect: Duration::from_secs(5),
        first_token: Duration::from_secs(10),
        idle: Duration::from_secs(10),
    };
    let cwd = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("acp-lean")
        .join(name);
    let _ = std::fs::remove_dir_all(&cwd);
    let acp = Acp::new(spec, cwd, AcpPool::default(), t);
    let mut req = Request::ask("default", "");
    req.messages = vec![Message::text(Role::User, "title?")];
    req.session = session.map(str::to_owned);
    let mut rx = acp.chat(&req);
    let mut out = String::new();
    while let Some(e) = rx.recv().await {
        if let Event::TextDelta { text: t } = e {
            out.push_str(&t);
        }
    }
    out
}

#[tokio::test]
async fn a_one_shot_request_to_claude_starts_a_lean_session() {
    let text = meta_seen("one-shot", None).await;
    let json = text.strip_prefix("meta=").unwrap();
    let meta: serde_json::Value = serde_json::from_str(json).unwrap();
    assert!(meta["systemPrompt"].is_string(), "{text}");
    assert_eq!(
        meta["claudeCode"]["options"]["tools"],
        serde_json::json!([])
    );
}

#[tokio::test]
async fn a_request_with_a_conversation_starts_the_plain_session() {
    assert_eq!(meta_seen("session", Some("c1")).await, "meta=null");
}
