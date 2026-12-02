//! Asking an agent for its remaining allowance, against the fake agent.

use std::path::Path;
use std::time::Duration;

use anybot_provider::{Acp, AcpPool, AgentSpec, ErrorKind, Timeouts};

const FAKE: &str = env!("CARGO_BIN_EXE_fake_acp_agent");

fn client(name: &str, kind: &str, words: &str) -> Acp {
    let spec = AgentSpec {
        key: format!("plan-{name}"),
        name: "測試 Agent".into(),
        command: format!("{FAKE} {words}"),
        login: "fake login".into(),
        kind: kind.into(),
    };
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("acp-plan")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    let t = Timeouts {
        connect: Duration::from_secs(5),
        first_token: Duration::from_secs(10),
        idle: Duration::from_secs(10),
    };
    Acp::new(spec, dir, AcpPool::default(), t)
}

#[tokio::test]
async fn claude_usage_report_becomes_four_rows() {
    let plan = client("claude", "claude", "usage").plan().await.unwrap();
    let rows: Vec<_> = plan
        .rows
        .iter()
        .map(|r| {
            (
                anybot_core::flat(&r.label),
                r.used_percent,
                r.severity.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        rows,
        [
            ("plan_5h".to_owned(), Some(32.0), Some("normal")),
            ("plan_week_all".to_owned(), Some(18.0), Some("normal")),
            (
                "plan_week_scoped(part=Opus)".to_owned(),
                Some(40.0),
                Some("warning")
            ),
            (
                "plan_week_scoped(part=Sonnet)".to_owned(),
                Some(5.0),
                Some("normal")
            ),
        ]
    );
    assert_eq!(plan.rows[0].resets_at_ms, Some(1_893_456_000_000));
    assert_eq!(plan.text, None);
}

#[tokio::test]
async fn codex_status_text_becomes_used_percent() {
    let plan = client("codex", "codex", "status").plan().await.unwrap();
    let rows: Vec<_> = plan
        .rows
        .iter()
        .map(|r| (anybot_core::flat(&r.label), r.used_percent))
        .collect();
    assert_eq!(
        rows,
        [
            ("plan_5h".to_owned(), Some(32.0)),
            ("plan_week".to_owned(), Some(10.0))
        ]
    );
    assert_eq!(
        plan.rows[0]
            .reset_text
            .as_deref()
            .map(anybot_core::flat)
            .as_deref(),
        Some("plan_reset_at(clock=14:30)")
    );
}

#[tokio::test]
async fn unparsable_answer_keeps_the_text() {
    let plan = client("text", "codex", "usagetext").plan().await.unwrap();
    assert!(plan.rows.is_empty());
    assert_eq!(plan.text.as_deref(), Some("Usage: plenty left, trust me"));
}

#[tokio::test]
async fn claude_without_raw_messages_has_no_rows() {
    // a kind that is not claude does not ask for raw messages, so the fake
    // sends no report and only its words come back
    let plan = client("noraw", "codex", "usage").plan().await.unwrap();
    assert!(plan.rows.is_empty());
    assert_eq!(plan.text.as_deref(), Some("usage shown"));
}

#[tokio::test]
async fn kinds_without_a_usage_command_are_unsupported() {
    let e = client("gemini", "gemini", "usage")
        .plan()
        .await
        .unwrap_err();
    assert_eq!(e.kind, ErrorKind::Unsupported);
}
