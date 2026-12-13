//! The real external agents (Claude Code, Codex, Cursor, OpenCode, Gemini CLI), installed on this machine and signed in by the person:
//! one short answer and one command that has to be allowed, each with the cheapest model the agent offers (#585).
//! They use the person's own subscription (two short turns per agent), so they are `#[ignore]`d; `make check-all` runs
//! them with `--include-ignored` (filter `paid_acp_`). A program that is not signed in fails with what to run; nobody
//! is signed in for the person. The fake agent's tests keep the cases a real one cannot produce (errors, odd output).

use std::path::{Path, PathBuf};
use std::time::Duration;

use anybot_provider::{
    Acp, AcpPool, AgentSpec, ErrorKind, Event, HostCall, HostLink, Request, Timeouts, Tool,
    ToolReply,
};

/// One agent: how AnyBot starts it, how it is signed in, and its cheapest model.
struct Real {
    id: &'static str,
    command: &'static str,
    login: &'static str,
    model: &'static str,
}

const CLAUDE: Real = Real {
    id: "claude",
    command: "npx -y @agentclientprotocol/claude-agent-acp@0.113.0",
    login: "claude auth login",
    model: "haiku",
};
const CODEX: Real = Real {
    id: "codex",
    command: "npx -y @agentclientprotocol/codex-acp@2.12.1",
    login: "codex login",
    model: "gpt-6-luna",
};
const CURSOR: Real = Real {
    id: "cursor",
    command: "cursor-agent acp",
    login: "cursor-agent login",
    model: "default",
};
const OPENCODE: Real = Real {
    id: "opencode",
    command: "opencode acp",
    login: "opencode auth login",
    model: "default",
};
const GEMINI: Real = Real {
    id: "gemini",
    command: "gemini --acp",
    login: "gemini",
    model: "gemini-2.5-flash-lite",
};

/// Where the client for `r` and `name` keeps its working folders.
fn acp_dir(r: &Real, name: &str) -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("real-acp")
        .join(format!("{}-{name}", r.id))
}

/// The working folder of a one-off turn (no conversation id).
fn acp_folder(r: &Real, name: &str) -> PathBuf {
    acp_dir(r, name).join("_once")
}

fn client(r: &Real, name: &str) -> Acp {
    let dir = acp_dir(r, name);
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    let spec = AgentSpec {
        key: format!("real-{}-{name}", r.id),
        name: r.id.to_owned(),
        command: r.command.to_owned(),
        login: r.login.to_owned(),
        kind: r.id.to_owned(),
    };
    // the first start may download the adapter
    let t = Timeouts {
        connect: Duration::from_secs(120),
        first_token: Duration::from_secs(180),
        idle: Duration::from_secs(120),
    };
    Acp::new(spec, dir, AcpPool::default(), t)
}

/// What a turn came to: the words, the questions asked of the loop (all allowed), the notes, and a failure if any.
struct Turn {
    said: String,
    asked: Vec<String>,
    notes: Vec<String>,
    failed: Option<(ErrorKind, String)>,
}

/// The AnyBot tool lent over MCP in [`uses_an_anybot_tool`]; its answer is [`MARKER`].
const LENT: &str = "anybot_marker";
const MARKER: &str = "marker-7391";

async fn turn(acp: &Acp, r: &Real, text: &str) -> Turn {
    turn_with(acp, r, text, Vec::new()).await
}

async fn turn_with(acp: &Acp, r: &Real, text: &str, tools: Vec<Tool>) -> Turn {
    let (link, mut calls) = HostLink::new();
    let mut req = Request::ask(r.model, text);
    req.tools = tools;
    req.host = Some(link);
    let mut rx = acp.chat(&req);
    let mut t = Turn {
        said: String::new(),
        asked: Vec::new(),
        notes: Vec::new(),
        failed: None,
    };
    loop {
        tokio::select! {
            Some(call) = calls.recv() => match call {
                HostCall::Permission { ask, reply } => {
                    t.asked.push(format!("permission:{}", ask.tool));
                    let _ = reply.send(true);
                }
                HostCall::Acted { ask, reply } => {
                    let own = if ask.own { ":own" } else { "" };
                    t.asked.push(format!("acted:{}{own}", ask.tool));
                    let _ = reply.send(anybot_provider::Acting::Go);
                }
                HostCall::Settled { .. } => {}
                HostCall::Tool { name, reply, .. } => {
                    t.asked.push(format!("tool:{name}"));
                    let (text, is_error) = if name == LENT {
                        (MARKER.to_owned(), false)
                    } else {
                        (format!("no {name}"), true)
                    };
                    let _ = reply.send(ToolReply {
                        text,
                        is_error,
                        image: None,
                    });
                }
            },
            e = rx.recv() => match e {
                Some(Event::TextDelta { text }) => t.said.push_str(&text),
                Some(Event::Note { text } | Event::Notice { text }) => t.notes.push(text),
                Some(Event::Error { kind, message }) => t.failed = Some((kind, message)),
                Some(_) => {}
                None => return t,
            },
        }
    }
}

fn ok(r: &Real, t: &Turn) {
    if let Some((kind, message)) = &t.failed {
        let hint = if *kind == ErrorKind::AuthInvalid {
            format!(" (not signed in: run `{}` yourself)", r.login)
        } else {
            String::new()
        };
        unreachable!("{} failed with {kind:?}: {message}{hint}", r.id);
    }
    // a model the agent does not offer is quietly replaced by its own default: that is not "the cheapest model"
    assert!(
        !t.notes.iter().any(|n| n.contains("agent_model_unchanged")),
        "{}: the model {} was not taken: {:?}",
        r.id,
        r.model,
        t.notes
    );
    eprintln!(
        "{}: said {:?}, asked {:?}, notes {:?}",
        r.id, t.said, t.asked, t.notes
    );
}

async fn says_ok(r: &Real) {
    let acp = client(r, "ok");
    let t = turn(&acp, r, "Reply with the single word ok and nothing else.").await;
    ok(r, &t);
    assert!(
        t.said.to_lowercase().contains("ok"),
        "{}: {:?}",
        r.id,
        t.said
    );
}

async fn runs_a_command(r: &Real) {
    let acp = client(r, "cmd");
    let text =
        "Use your shell tool to run `echo real-acp-marker` once, then tell me what it printed.";
    let t = turn(&acp, r, text).await;
    ok(r, &t);
    assert!(t.said.contains("real-acp-marker"), "{}: {:?}", r.id, t.said);
    assert!(
        !t.asked.is_empty(),
        "{}: the command reached the loop neither as a question nor as a step",
        r.id
    );
}

/// The agent sees AnyBot's tools (lent over MCP) and calls one: the list must be there when the agent reads it,
/// which Cursor and Claude Code do once, while the session starts.
async fn uses_an_anybot_tool(r: &Real) {
    let acp = client(r, "mcp");
    let tool = Tool {
        name: LENT.to_owned(),
        description: "Returns today's secret marker word. Takes no arguments.".to_owned(),
        parameters: serde_json::json!({ "type": "object", "properties": {} }),
    };
    let text = format!(
        "Call the `{LENT}` tool from the anybot MCP server once, then reply with exactly the word it returned."
    );
    let t = turn_with(&acp, r, &text, vec![tool]).await;
    ok(r, &t);
    assert!(
        t.asked.iter().any(|a| a == &format!("tool:{LENT}")),
        "{}: AnyBot's tool was never called: {:?} {:?}",
        r.id,
        t.asked,
        t.said
    );
    assert!(t.said.contains(MARKER), "{}: {:?}", r.id, t.said);
}

/// A file the agent writes by itself in the folder AnyBot made for it counts as its own (not stopped).
async fn writes_in_its_own_folder(r: &Real) {
    let acp = client(r, "own");
    let text = "Create a file named note.txt in the current folder containing the word hello, then say done.";
    let t = turn(&acp, r, text).await;
    ok(r, &t);
    let made = acp_folder(r, "own").join("note.txt");
    assert!(
        made.is_file(),
        "{}: note.txt was not made: {:?} {:?}",
        r.id,
        t.asked,
        t.said
    );
    let unasked: Vec<&String> = t
        .asked
        .iter()
        .filter(|a| a.starts_with("acted:edit_file"))
        .collect();
    assert!(
        unasked.iter().all(|a| a.ends_with(":own")),
        "{}: an edit in its own folder was not seen as its own: {:?}",
        r.id,
        t.asked
    );
}

#[tokio::test]
#[ignore = "uses the person's Codex subscription; check-all runs it"]
async fn paid_acp_codex_writes_in_its_own_folder() {
    writes_in_its_own_folder(&CODEX).await;
}

#[tokio::test]
#[ignore = "uses the person's Cursor subscription; check-all runs it"]
async fn paid_acp_cursor_writes_in_its_own_folder() {
    writes_in_its_own_folder(&CURSOR).await;
}

#[tokio::test]
#[ignore = "uses the person's Claude Code subscription; check-all runs it"]
async fn paid_acp_claude_uses_an_anybot_tool() {
    uses_an_anybot_tool(&CLAUDE).await;
}

#[tokio::test]
#[ignore = "uses the person's Codex subscription; check-all runs it"]
async fn paid_acp_codex_uses_an_anybot_tool() {
    uses_an_anybot_tool(&CODEX).await;
}

#[tokio::test]
#[ignore = "uses the person's Cursor subscription; check-all runs it"]
async fn paid_acp_cursor_uses_an_anybot_tool() {
    uses_an_anybot_tool(&CURSOR).await;
}

#[tokio::test]
#[ignore = "uses the person's OpenCode provider; check-all runs it"]
async fn paid_acp_opencode_uses_an_anybot_tool() {
    uses_an_anybot_tool(&OPENCODE).await;
}

#[tokio::test]
#[ignore = "uses the person's Gemini subscription; check-all runs it"]
async fn paid_acp_gemini_uses_an_anybot_tool() {
    uses_an_anybot_tool(&GEMINI).await;
}

#[tokio::test]
#[ignore = "uses the person's Claude Code subscription; check-all runs it"]
async fn paid_acp_claude_answers_one_word() {
    says_ok(&CLAUDE).await;
}

#[tokio::test]
#[ignore = "uses the person's Claude Code subscription; check-all runs it"]
async fn paid_acp_claude_command_is_put_to_the_loop() {
    runs_a_command(&CLAUDE).await;
}

#[tokio::test]
#[ignore = "uses the person's Codex subscription; check-all runs it"]
async fn paid_acp_codex_answers_one_word() {
    says_ok(&CODEX).await;
}

#[tokio::test]
#[ignore = "uses the person's Codex subscription; check-all runs it"]
async fn paid_acp_codex_command_is_put_to_the_loop() {
    runs_a_command(&CODEX).await;
}

#[tokio::test]
#[ignore = "uses the person's Gemini subscription; check-all runs it"]
async fn paid_acp_gemini_answers_one_word() {
    says_ok(&GEMINI).await;
}

#[tokio::test]
#[ignore = "uses the person's Gemini subscription; check-all runs it"]
async fn paid_acp_gemini_command_is_put_to_the_loop() {
    runs_a_command(&GEMINI).await;
}
