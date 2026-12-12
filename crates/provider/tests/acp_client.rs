//! Level A: the agent's `fs/*` and `terminal/*` requests become AnyBot tool
//! calls through the loop (the fake agent's `aclient` words).

use std::path::{Path, PathBuf};
use std::time::Duration;

use anybot_provider::{
    Acp, AcpPool, AgentSpec, Event, HostCall, HostLink, Level, Request, Timeouts, Tool, ToolReply,
};
use serde_json::{Value, json};

const FAKE: &str = env!("CARGO_BIN_EXE_fake_acp_agent");

fn client(name: &str) -> Acp {
    let dir: PathBuf = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("acp-client")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    let spec = AgentSpec {
        key: format!("c-{name}"),
        name: "Fake".into(),
        command: format!("{FAKE} aclient"),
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

fn tool(name: &str) -> Tool {
    Tool {
        name: name.into(),
        description: "a tool".into(),
        parameters: json!({ "type": "object", "properties": {} }),
    }
}

fn files_tools() -> Vec<Tool> {
    vec![tool("read_file"), tool("edit_file"), tool("shell")]
}

/// Run a turn; every tool call goes to `answer`, which gives the reply.
/// Returns the agent's words and the calls as `(name, args)`.
async fn run(
    acp: &Acp,
    text: &str,
    tools: Vec<Tool>,
    answer: impl Fn(&str, &Value) -> ToolReply,
) -> (String, Vec<(String, Value)>) {
    let (link, mut calls) = HostLink::new();
    let mut req = Request::ask("default", text);
    req.tools = tools;
    req.host = Some(link);
    let mut rx = acp.chat(&req);
    let (mut said, mut seen) = (String::new(), Vec::new());
    loop {
        tokio::select! {
            Some(call) = calls.recv() => {
                if let HostCall::Tool { name, args, reply } = call {
                    let _ = reply.send(answer(&name, &args));
                    seen.push((name, args));
                }
            }
            e = rx.recv() => match e {
                Some(Event::TextDelta { text }) => said.push_str(&text),
                Some(_) => {}
                None => return (said, seen),
            },
        }
    }
}

fn ok(text: &str) -> ToolReply {
    ToolReply {
        text: text.into(),
        is_error: false,
        image: None,
    }
}

#[tokio::test]
async fn reads_and_writes_become_the_file_tools() {
    let acp = client("files");
    let text = "fs_read:/work/a.txt\nfs_write:/work/b.txt|hello";
    let (said, seen) = run(&acp, text, files_tools(), |name, _| {
        ok(if name == "read_file" {
            "     1\tone\n     2\ttwo"
        } else {
            "ok"
        })
    })
    .await;
    assert!(said.contains("caps=fs:true,terminal:true;"), "{said}");
    assert!(said.contains("fs_read=one|two;"), "{said}");
    assert!(said.contains("fs_write=ok;"), "{said}");
    assert_eq!(seen[0].0, "read_file");
    assert_eq!(seen[0].1["path"], "/work/a.txt");
    assert_eq!(seen[1].0, "edit_file");
    assert_eq!(seen[1].1["new_text"], "hello");
    assert_eq!(seen[1].1["old_text"], "");
}

#[tokio::test]
async fn a_terminal_is_a_shell_call_whose_output_and_code_come_back() {
    let acp = client("terminal");
    let (said, seen) = run(&acp, "term:echo hi", files_tools(), |_, _| ok("hi")).await;
    assert!(said.contains("term=hi;exit=0;"), "{said}");
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].0, "shell");
    assert_eq!(seen[0].1["command"], "echo hi");
    let (said, _) = run(
        &client("terminal-bad"),
        "term:false",
        files_tools(),
        |_, _| ToolReply {
            text: "refused".into(),
            is_error: true,
            image: None,
        },
    )
    .await;
    assert!(said.contains("term=refused;exit=1;"), "{said}");
}

#[tokio::test]
async fn a_refused_file_call_is_an_error_for_the_agent() {
    let acp = client("refused");
    let (said, _) = run(&acp, "fs_read:/etc/shadow", files_tools(), |_, _| {
        ToolReply {
            text: "not allowed".into(),
            is_error: true,
            image: None,
        }
    })
    .await;
    assert!(said.contains("fs_read=error;"), "{said}");
}

#[tokio::test]
async fn without_the_file_tools_the_client_is_not_offered() {
    let acp = client("no-tools");
    let (said, seen) = run(
        &acp,
        "fs_read:/etc/hosts",
        vec![tool("read_file")],
        |_, _| ok("x"),
    )
    .await;
    assert!(said.contains("caps=fs:false,terminal:false;"), "{said}");
    assert!(seen.is_empty());
}

#[tokio::test]
async fn the_connection_test_sees_the_agent_use_the_client_and_says_level_a() {
    let acp = client("level");
    let probe = acp.check("check").await.map(|p| p.level);
    assert_eq!(probe, Ok(Level::A));
    // a probe alone does not run a prompt, so it cannot tell
    assert_eq!(acp.probe().await.map(|p| p.level), Ok(Level::B));
}
