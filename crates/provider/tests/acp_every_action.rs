//! NFR-prov-4: every action of an external agent goes through AnyBot. For each
//! level, what the agent does either becomes an AnyBot tool call (A: its own
//! files and terminal, B: MCP tools) or is put to the gate (permission
//! questions, actions taken unasked); when nothing listens (C), it is refused
//! or cut off. Nothing is done by the agent's request alone.

use std::path::{Path, PathBuf};
use std::time::Duration;

use anybot_provider::{
    Acp, AcpPool, Acting, AgentSpec, Event, HostCall, HostLink, Request, Timeouts, Tool, ToolReply,
};
use serde_json::json;

const FAKE: &str = env!("CARGO_BIN_EXE_fake_acp_agent");

fn client(name: &str, words: &str) -> Acp {
    let dir: PathBuf = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("acp-every")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    let spec = AgentSpec {
        key: format!("e-{name}"),
        name: "Fake".into(),
        command: format!("{FAKE} {words}"),
        login: "fake login".into(),
        kind: "fake".into(),
    };
    let t = Timeouts {
        connect: Duration::from_secs(5),
        first_token: Duration::from_secs(10),
        idle: Duration::from_secs(10),
    };
    Acp::new(spec, dir, AcpPool::default(), t)
}

fn tools() -> Vec<Tool> {
    ["read_file", "edit_file", "shell", "now"]
        .iter()
        .map(|n| Tool {
            name: (*n).into(),
            description: "a tool".into(),
            parameters: json!({ "type": "object", "properties": {} }),
        })
        .collect()
}

/// What a run came to: what the agent said, how each of its actions reached
/// the loop (`tool:NAME`, `permission`, `acted`), and the events.
struct Seen {
    said: String,
    reached: Vec<String>,
    events: Vec<Event>,
}

/// Run a turn with a loop listening (`listening`) or none, answering every
/// call with "yes".
async fn run(acp: &Acp, text: &str, listening: bool) -> Seen {
    let (link, mut calls) = HostLink::new();
    let mut req = Request::ask("default", text);
    if listening {
        req.tools = tools();
        req.host = Some(link);
    }
    let mut rx = acp.chat(&req);
    let mut seen = Seen {
        said: String::new(),
        reached: Vec::new(),
        events: Vec::new(),
    };
    loop {
        tokio::select! {
            Some(call) = calls.recv() => match call {
                HostCall::Tool { name, reply, .. } => {
                    seen.reached.push(format!("tool:{name}"));
                    let _ = reply.send(ToolReply {
                        text: "ok".into(),
                        is_error: false,
                        image: None,
                    });
                }
                HostCall::Permission { reply, .. } => {
                    seen.reached.push("permission".into());
                    let _ = reply.send(true);
                }
                HostCall::Acted { reply, .. } => {
                    seen.reached.push("acted".into());
                    let _ = reply.send(Acting::Go);
                }
                HostCall::Settled { .. } => {}
            },
            e = rx.recv() => match e {
                Some(Event::TextDelta { text }) => seen.said.push_str(&text),
                Some(e) => seen.events.push(e),
                None => return seen,
            },
        }
    }
}

// FR-prov-15, NFR-prov-4
#[tokio::test]
async fn level_a_files_and_terminal_become_tool_calls() {
    let acp = client("a", "aclient");
    let text = "fs_read:/x/a\nfs_write:/x/b|c\nterm:ls";
    let seen = run(&acp, text, true).await;
    assert_eq!(
        seen.reached,
        ["tool:read_file", "tool:edit_file", "tool:shell"],
        "{}",
        seen.said
    );
}

// NFR-prov-4
#[tokio::test]
async fn level_b_every_kind_of_action_reaches_the_loop() {
    // MCP tool call
    let mcp = run(&client("b-mcp", "mcp"), "call:now {}", true).await;
    assert_eq!(mcp.reached, ["tool:now"]);
    // a permission question
    let ask = run(&client("b-ask", "permopts"), "perm:execute|ls", true).await;
    assert_eq!(ask.reached, ["permission"]);
    // an action taken without asking (Codex style)
    let acted = run(&client("b-acted", "codexlike"), "look", true).await;
    assert_eq!(acted.reached, ["acted"]);
    // and one that is not on offer is not run at all
    let hidden = run(&client("b-hidden", "mcp"), "call:rm_rf {}", true).await;
    assert!(hidden.reached.is_empty() && hidden.said.contains("No such tool"));
}

// NFR-prov-4
#[tokio::test]
async fn level_c_nothing_listening_means_refused_or_cut_off() {
    // fs and terminal are not offered, so the agent's own file work is not done by us
    let a = run(&client("c-a", "aclient"), "fs_write:/x/b|c\nterm:ls", false).await;
    assert!(a.reached.is_empty());
    assert!(
        a.said.contains("caps=fs:false,terminal:false;"),
        "{}",
        a.said
    );
    // and the connection test, which does offer them, answers every request with an error
    let tested = client("c-test", "aclient").check("hi").await;
    assert!(tested.is_ok());
    // a permission question is cancelled
    let ask = run(&client("c-ask", "permopts"), "perm:execute|ls", false).await;
    assert!(
        ask.reached.is_empty() && ask.said.contains("picked=cancelled;"),
        "{}",
        ask.said
    );
    // an action taken unasked ends the turn with a notice
    let acted = run(&client("c-acted", "tool"), "go", false).await;
    assert!(
        acted
            .events
            .iter()
            .any(|e| matches!(e, Event::Notice { .. })),
        "{:?}",
        acted.events
    );
}

#[tokio::test]
async fn level_a_is_not_offered_when_the_file_tools_are_missing() {
    // asked without edit_file/shell on offer: the agent is not told it may use fs/terminal
    let acp = client("a-missing", "aclient");
    let (link, mut calls) = HostLink::new();
    let mut req = Request::ask("default", "fs_write:/x/b|c");
    req.tools = tools().into_iter().filter(|t| t.name == "now").collect();
    req.host = Some(link);
    let mut rx = acp.chat(&req);
    let mut said = String::new();
    while let Some(e) = rx.recv().await {
        if let Event::TextDelta { text } = e {
            said.push_str(&text);
        }
    }
    assert!(calls.try_recv().is_err());
    assert!(said.contains("caps=fs:false,terminal:false;"), "{said}");
}
