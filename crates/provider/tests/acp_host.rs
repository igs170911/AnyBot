//! The external-agent client with AnyBot's loop on the other end: MCP tools,
//! permission questions, actions the agent takes itself, signing in.

use std::path::{Path, PathBuf};
use std::time::Duration;

use anybot_provider::{
    Acp, AcpPool, Acting, AgentSpec, ErrorKind, Event, Failure, HostCall, HostLink, Level, Request,
    Timeouts, Tool, ToolReply,
};
use serde_json::json;

const FAKE: &str = env!("CARGO_BIN_EXE_fake_acp_agent");

fn client(name: &str, words: &str) -> Acp {
    client_of(name, words, "fake")
}

fn client_of(name: &str, words: &str, kind: &str) -> Acp {
    let dir: PathBuf = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("acp-host")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    let spec = AgentSpec {
        key: format!("h-{words}"),
        name: "Fake".into(),
        command: format!("{FAKE} {words}"),
        login: "fake login".into(),
        kind: kind.into(),
    };
    let t = Timeouts {
        connect: Duration::from_secs(5),
        first_token: Duration::from_secs(10),
        idle: Duration::from_secs(10),
    };
    Acp::new(spec, dir, AcpPool::default(), t)
}

fn tool(name: &str) -> Tool {
    Tool {
        name: name.into(),
        description: "a tool".into(),
        parameters: json!({ "type": "object", "properties": {} }),
    }
}

fn request(text: &str, tools: Vec<Tool>) -> (Request, tokio::sync::mpsc::Receiver<HostCall>) {
    let (link, calls) = HostLink::new();
    let mut r = Request::ask("default", text);
    r.tools = tools;
    r.host = Some(link);
    (r, calls)
}

/// Run a turn, answering what the agent asks with `answer`; returns the
/// agent's words and the calls it made, as `(kind, text)`.
async fn run(
    acp: &Acp,
    req: Request,
    mut calls: tokio::sync::mpsc::Receiver<HostCall>,
    answer: impl Fn(&HostCall) -> bool,
) -> (String, Vec<(String, String)>, Vec<Event>) {
    let mut rx = acp.chat(&req);
    let (mut said, mut seen, mut all) = (String::new(), Vec::new(), Vec::new());
    loop {
        tokio::select! {
            Some(call) = calls.recv() => {
                let yes = answer(&call);
                match call {
                    HostCall::Tool { name, reply, .. } => {
                        seen.push(("tool".to_owned(), name.clone()));
                        let text = format!("ran {name}");
                        let _ = reply.send(ToolReply {
                            text,
                            is_error: !yes,
                            image: None,
                        });
                    }
                    HostCall::Permission { ask, reply } => {
                        seen.push((format!("permission:{}", ask.tool), ask.args.to_string()));
                        let _ = reply.send(yes);
                    }
                    HostCall::Acted { ask, reply } => {
                        let own = if ask.own { ":own" } else { "" };
                        seen.push((format!("acted:{}{own}", ask.tool), ask.title));
                        let _ = reply.send(if yes { Acting::Go } else { Acting::Guard });
                    }
                    HostCall::Settled { .. } => {}
                }
            }
            e = rx.recv() => match e {
                Some(Event::TextDelta { text }) => said.push_str(&text),
                Some(e) => all.push(e),
                None => return (said, seen, all),
            },
        }
    }
}

#[tokio::test]
async fn mcp_lists_only_the_given_tools_and_calls_go_to_the_loop() {
    let acp = client("mcp", "mcp");
    let (req, calls) = request(
        "call:read_file {\"path\":\"a\"}",
        vec![tool("read_file"), tool("shell")],
    );
    let (said, seen, _) = run(&acp, req, calls, |_| true).await;
    assert!(said.contains("mcp_list=read_file,shell;"), "{said}");
    assert!(
        said.contains("mcp_result=ran read_file;error=false"),
        "{said}"
    );
    assert_eq!(seen, vec![("tool".to_owned(), "read_file".to_owned())]);
}

#[tokio::test]
async fn an_agent_that_lists_tools_when_the_session_starts_still_gets_them() {
    // Cursor and Claude Code read the MCP tool list during `session/new`,
    // before the first prompt; an empty list then would hide every tool.
    let acp = client("mcp-early", "mcp mcpearly");
    let (req, calls) = request(
        "call:read_file {}",
        vec![tool("read_file"), tool("browser")],
    );
    let (said, seen, _) = run(&acp, req, calls, |_| true).await;
    assert!(
        said.contains("mcp_list=read_file,browser;told=yes;"),
        "{said}"
    );
    assert!(
        said.contains("mcp_result=ran read_file;error=false"),
        "{said}"
    );
    assert_eq!(seen, vec![("tool".to_owned(), "read_file".to_owned())]);
}

/// The agent's pid as the fake one reports it.
fn pid_of(said: &str) -> &str {
    said.split("pid=")
        .nth(1)
        .and_then(|r| r.split(';').next())
        .unwrap_or("")
}

#[tokio::test]
async fn a_tool_added_between_turns_reaches_the_agent_and_it_is_told() {
    let acp = client("mcp-grow", "mcp mcpearly");
    let turn = |tools: Vec<Tool>| {
        let (mut req, calls) = request("hi", tools);
        req.session = Some("grow".into());
        (req, calls)
    };
    let (req, calls) = turn(vec![tool("read_file")]);
    let (first, _, _) = run(&acp, req, calls, |_| true).await;
    assert!(first.contains("mcp_list=read_file;told=yes;"), "{first}");

    let (req, calls) = turn(vec![tool("read_file"), tool("browser")]);
    let (second, _, _) = run(&acp, req, calls, |_| true).await;
    assert!(
        second.contains("mcp_list=read_file,browser;told=yes;"),
        "{second}"
    );

    let (req, calls) = turn(vec![tool("read_file"), tool("browser")]);
    let (third, _, _) = run(&acp, req, calls, |_| true).await;
    // nothing changed: the same program goes on and is not told again
    assert!(
        third.contains("mcp_list=read_file,browser;told=no;"),
        "{third}"
    );
    assert_eq!(pid_of(&second), pid_of(&third));
}

#[tokio::test]
async fn a_tool_the_bot_may_not_use_is_not_called() {
    let acp = client("mcp-hidden", "mcp");
    let (req, calls) = request("call:shell {}", vec![tool("read_file")]);
    let (said, seen, _) = run(&acp, req, calls, |_| true).await;
    assert!(said.contains("mcp_list=read_file;"), "{said}");
    assert!(said.contains("No such tool: shell;error=true"), "{said}");
    assert!(seen.is_empty());
}

#[tokio::test]
async fn a_refused_call_comes_back_as_an_error_result() {
    let acp = client("mcp-deny", "mcp");
    let (req, calls) = request("call:read_file {}", vec![tool("read_file")]);
    let (said, _, _) = run(&acp, req, calls, |_| false).await;
    assert!(said.contains("error=true"), "{said}");
}

#[tokio::test]
async fn many_calls_each_reach_the_loop() {
    let acp = client("mcp-many", "mcp");
    let (req, calls) = request("call:read_file {}\nrepeat:3", vec![tool("read_file")]);
    let (_, seen, _) = run(&acp, req, calls, |_| true).await;
    assert_eq!(seen.len(), 3);
}

#[tokio::test]
async fn permission_questions_become_rules_tools_and_the_matching_option() {
    let acp = client("perm-yes", "permopts");
    let (req, calls) = request("perm:execute|ls -la", Vec::new());
    let (said, seen, _) = run(&acp, req, calls, |_| true).await;
    assert!(said.contains("picked=once;"), "{said}");
    assert_eq!(
        seen,
        vec![(
            "permission:shell".to_owned(),
            "{\"command\":\"ls -la\"}".to_owned()
        )]
    );
    let acp = client("perm-no", "permopts");
    let (req, calls) = request("perm:edit|/tmp/x", Vec::new());
    let (said, seen, _) = run(&acp, req, calls, |_| false).await;
    assert!(said.contains("picked=no;"), "{said}");
    assert_eq!(seen[0].0, "permission:edit_file");
}

#[tokio::test]
async fn an_action_the_agent_takes_by_itself_counts_once_and_is_not_cut() {
    let acp = client("auto", "autotool");
    let (req, calls) = request("go", Vec::new());
    let (said, seen, all) = run(&acp, req, calls, |_| true).await;
    assert!(said.contains("auto done;"), "{said}");
    assert_eq!(
        seen,
        vec![("acted:read_file".to_owned(), "Read notes".to_owned())]
    );
    assert!(matches!(all.last(), Some(Event::Done { .. })), "{all:?}");
}

#[tokio::test]
async fn refusing_an_action_ends_the_turn() {
    let acp = client("auto-no", "autotool");
    let (req, calls) = request("go", Vec::new());
    let (said, _, all) = run(&acp, req, calls, |_| false).await;
    assert!(!said.contains("auto done;"), "{said}");
    assert!(
        all.iter().any(|e| matches!(e, Event::Notice { .. })),
        "{all:?}"
    );
}

#[tokio::test]
async fn the_agent_is_signed_in_with_authenticate_and_session_new_is_retried() {
    let acp = client("oauth", "oauth");
    let (req, calls) = request("hi", Vec::new());
    let (said, _, all) = run(&acp, req, calls, |_| true).await;
    assert!(said.contains("one two three"), "{said}");
    assert!(matches!(all.last(), Some(Event::Done { .. })), "{all:?}");
}

#[tokio::test]
async fn a_failed_authenticate_shows_the_login_error() {
    let acp = client("oauthfail", "oauthfail");
    let (req, calls) = request("hi", Vec::new());
    let (_, _, all) = run(&acp, req, calls, |_| true).await;
    let kind = all.iter().find_map(|e| match e {
        Event::Error { kind, .. } => Some(*kind),
        _ => None,
    });
    assert_eq!(kind, Some(ErrorKind::AuthInvalid), "{all:?}");
    assert_eq!(acp.probe().await.err(), Some(Failure::Login));
}

#[tokio::test]
async fn the_level_follows_what_the_agent_advertises() {
    assert_eq!(
        client("l-b", "mcp").probe().await.map(|p| p.level),
        Ok(Level::B)
    );
    assert_eq!(
        client("l-c", "echo").probe().await.map(|p| p.level),
        Ok(Level::C)
    );
}

#[tokio::test]
async fn a_codex_like_agent_is_put_in_workspace_mode_and_its_own_command_is_counted() {
    // in workspace-write Codex runs `ls`, `printf hi > hi.txt` unasked inside
    // its sandbox (real codex-acp 2.12.1, 12-11): they are its own, not
    // something the rules must have allowed, or every turn is stopped
    let acp = client_of("codexlike", "codexlike", "codex");
    let (req, calls) = request("check the disk", Vec::new());
    let (said, seen, all) = run(&acp, req, calls, |_| true).await;
    assert!(said.contains("mode=workspace-write;disk ok;"), "{said}");
    // where its sandbox cannot start (no bubblewrap here), nothing keeps it in: the rules judge it
    let bwrap = std::process::Command::new("bwrap")
        .args(["--unshare-net", "--ro-bind", "/", "/", "true"])
        .output();
    let confined = !cfg!(target_os = "linux") || bwrap.is_ok_and(|o| o.status.success());
    let how = if confined {
        "acted:shell:own"
    } else {
        "acted:shell"
    };
    assert_eq!(seen, vec![(how.to_owned(), "df -h".to_owned())]);
    assert!(matches!(all.last(), Some(Event::Done { .. })), "{all:?}");
}

#[tokio::test]
async fn a_mode_is_only_set_for_the_kinds_that_have_one() {
    let acp = client_of("codexlike-other", "codexlike", "grok");
    let (req, calls) = request("check", Vec::new());
    let (said, seen, _) = run(&acp, req, calls, |_| true).await;
    assert!(said.contains("mode=agent;"), "{said}");
    // no sandbox of its own keeps it in: its command is for the rules
    assert_eq!(seen, vec![("acted:shell".to_owned(), "df -h".to_owned())]);
}

#[tokio::test]
async fn a_codex_like_command_the_rules_would_not_allow_stops_with_a_notice() {
    let acp = client_of("codexlike-guard", "codexlike", "codex");
    let (req, calls) = request("check the disk", Vec::new());
    let (said, _, all) = run(&acp, req, calls, |_| false).await;
    assert!(!said.contains("disk ok"), "{said}");
    assert!(
        all.iter().any(|e| matches!(e, Event::Notice { .. })),
        "{all:?}"
    );
}
