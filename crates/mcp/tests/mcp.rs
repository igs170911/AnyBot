//! The MCP client against a real MCP server process (the fake one of this crate), over stdio and streamable HTTP.

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::Duration;

use anybot_mcp::{Mcp, Secrets};
use anybot_store::{Db, McpRow, NewMcp};
use anybot_tools::test_support::{AcceptAll, Setup, setup};
use anybot_tools::{BoxFuture, Tool, ToolSource};
use serde_json::{Value, json};

const FAKE: &str = env!("CARGO_BIN_EXE_fake_mcp_server");

struct Vault4;

impl Secrets for Vault4 {
    fn reveal<'a>(&'a self, _db: &'a Db, id: i64) -> BoxFuture<'a, Option<String>> {
        Box::pin(async move { (id == 4).then(|| "opened-secret".to_owned()) })
    }
}

fn mcp() -> Mcp {
    Mcp::new(Arc::new(Vault4), Arc::new(AcceptAll)).with_pause(Duration::from_millis(20))
}

fn stdio_row(name: &str, env: Value) -> NewMcp {
    NewMcp {
        name: name.to_owned(),
        transport: "stdio".to_owned(),
        command: FAKE.to_owned(),
        args: Vec::new(),
        env,
        url: String::new(),
        headers: json!({}),
        enabled: true,
    }
}

/// The value, or stop the test with `what` (helpers are not test functions to clippy, so no `unwrap`).
fn ok<T, E: std::fmt::Debug>(r: Result<T, E>, what: &str) -> T {
    match r {
        Ok(v) => v,
        Err(e) => unreachable!("{what}: {e:?}"),
    }
}

async fn linked(s: &Setup, new: NewMcp) -> McpRow {
    let row = ok(s.db.add_mcp_server(new).await, "add the server");
    ok(
        s.db.set_mcp_server_bots(row.id, vec![s.bot]).await,
        "link it",
    );
    row
}

async fn offered(m: &Mcp, s: &Setup) -> Vec<Arc<dyn Tool>> {
    m.tools_for(&s.db, s.bot).await
}

fn named(tools: &[Arc<dyn Tool>], name: &str) -> Arc<dyn Tool> {
    match tools.iter().find(|t| t.name() == name) {
        Some(t) => t.clone(),
        None => unreachable!("no tool {name}"),
    }
}

async fn run(s: &Setup, tool: &Arc<dyn Tool>, call: &str, args: Value) -> anybot_tools::ToolOutput {
    let (ctx, _stop) = s.ctx(call);
    tool.run(args, ctx).await
}

// a Bot linked to an enabled server is offered each tool as mcp__<server>__<tool>, read-only ones marked
#[tokio::test]
async fn stdio_tools_are_offered_named_and_marked_and_they_run() {
    let s = setup("mcp-it-stdio", 1).await;
    linked(&s, stdio_row("fake", json!({}))).await;
    let m = mcp();
    let tools = offered(&m, &s).await;
    assert_eq!(named(&tools, "mcp__fake__echo").kind(), Some("read"));
    assert_eq!(named(&tools, "mcp__fake__add_note").kind(), Some("run"));
    assert!(
        named(&tools, "mcp__fake__echo")
            .description()
            .contains("Say the text back")
    );
    assert_eq!(
        named(&tools, "mcp__fake__echo").schema()["properties"]["text"]["type"],
        "string"
    );
    let echo = run(
        &s,
        &named(&tools, "mcp__fake__echo"),
        "c/1",
        json!({"text": "hi"}),
    )
    .await;
    assert_eq!((echo.is_error, echo.text.as_str()), (false, "echo: hi"));
    let fail = run(&s, &named(&tools, "mcp__fake__fail"), "c/2", json!({})).await;
    assert!(fail.is_error && fail.text.contains("on purpose"));
    let pic = run(&s, &named(&tools, "mcp__fake__picture"), "c/3", json!({})).await;
    assert_eq!(pic.detail.unwrap_or_default()["kind"], "file");
    assert!(m.find("mcp__fake__echo").is_some() && m.find("mcp__fake__nope").is_none());
    let status = m.status(1).await;
    assert!(status.connected && status.failure.is_none() && status.tools == tools.len());
}

#[tokio::test]
async fn a_server_nobody_may_use_is_not_offered_and_is_not_even_started() {
    let s = setup("mcp-it-unlinked", 1).await;
    let row =
        s.db.add_mcp_server(stdio_row("fake", json!({})))
            .await
            .unwrap();
    let m = mcp();
    assert!(offered(&m, &s).await.is_empty(), "not linked");
    s.db.set_mcp_server_bots(row.id, vec![s.bot]).await.unwrap();
    let off = anybot_store::McpPatch {
        enabled: Some(false),
        ..Default::default()
    };
    s.db.update_mcp_server(row.id, off).await.unwrap();
    assert!(offered(&m, &s).await.is_empty(), "disabled");
    assert!(!m.status(row.id).await.connected);
}

#[tokio::test]
async fn the_list_is_read_again_after_the_server_says_it_changed() {
    let s = setup("mcp-it-changed", 1).await;
    linked(&s, stdio_row("fake", json!({}))).await;
    let m = mcp();
    let tools = offered(&m, &s).await;
    assert!(tools.iter().all(|t| t.name() != "mcp__fake__extra"));
    run(&s, &named(&tools, "mcp__fake__grow"), "c/1", json!({})).await;
    for _ in 0..100 {
        if offered(&m, &s)
            .await
            .iter()
            .any(|t| t.name() == "mcp__fake__extra")
        {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("the new tool never showed up");
}

// the process ends in the middle of a call; the next need connects again
#[tokio::test]
async fn a_connection_that_died_is_made_again() {
    let s = setup("mcp-it-reconnect", 1).await;
    linked(&s, stdio_row("fake", json!({}))).await;
    let m = mcp();
    let tools = offered(&m, &s).await;
    let quit = run(&s, &named(&tools, "mcp__fake__quit"), "c/1", json!({})).await;
    assert!(quit.is_error, "{}", quit.text);
    // the first need after the crash may still meet the dead connection; one after that is on a new one
    for _ in 0..100 {
        let tools = offered(&m, &s).await;
        if let Some(echo) = tools.iter().find(|t| t.name() == "mcp__fake__echo") {
            let out = run(&s, echo, "c/2", json!({"text": "back"})).await;
            if out.text == "echo: back" {
                return;
            }
        }
        tokio::time::sleep(Duration::from_millis(30)).await;
    }
    panic!("never reconnected");
}

#[tokio::test]
async fn a_server_that_cannot_start_is_a_failure_with_a_code_and_no_tools() {
    let s = setup("mcp-it-fail", 1).await;
    let mut new = stdio_row("broken", json!({}));
    new.command = "/nonexistent/anybot-mcp-server".to_owned();
    let row = linked(&s, new).await;
    let m = mcp();
    assert!(offered(&m, &s).await.is_empty());
    let status = m.status(row.id).await;
    let code = status.failure.map(|e| e.code().0);
    assert_eq!(code, Some("mcp_connect_failed"));
    let err = m.test(&s.db, &row).await.unwrap_err();
    assert_eq!(err.code().0, "mcp_connect_failed");
}

// env values are given to the child as they are, or opened from the vault first
#[tokio::test]
async fn env_values_and_secret_references_reach_the_child() {
    let s = setup("mcp-it-env", 1).await;
    let env = json!({"PLAIN_VAR": "plain", "SECRET_VAR": {"secret": 4}});
    linked(&s, stdio_row("fake", env)).await;
    let tools = offered(&mcp(), &s).await;
    let getenv = named(&tools, "mcp__fake__getenv");
    let plain = run(&s, &getenv, "c/1", json!({"text": "PLAIN_VAR"})).await;
    let secret = run(&s, &getenv, "c/2", json!({"text": "SECRET_VAR"})).await;
    assert_eq!(
        (plain.text.as_str(), secret.text.as_str()),
        ("plain", "opened-secret")
    );
    let mut bad = stdio_row("bad", json!({"X": {"secret": 77}}));
    bad.name = "bad".into();
    let row = s.db.add_mcp_server(bad).await.unwrap();
    let err = mcp().test(&s.db, &row).await.unwrap_err();
    assert_eq!(
        err.code(),
        ("mcp_secret_unreadable", vec![("id", "77".to_owned())])
    );
}

#[tokio::test]
async fn test_lists_the_tools_with_their_read_only_flags() {
    let s = setup("mcp-it-test", 1).await;
    let row =
        s.db.add_mcp_server(stdio_row("fake", json!({})))
            .await
            .unwrap();
    let list = mcp().test(&s.db, &row).await.unwrap();
    let echo = list.iter().find(|t| t.name == "mcp__fake__echo").unwrap();
    let note = list
        .iter()
        .find(|t| t.name == "mcp__fake__add_note")
        .unwrap();
    assert!(echo.read_only && !note.read_only);
}

struct HttpFake(Child);

impl Drop for HttpFake {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn http_fake() -> (HttpFake, u16) {
    let mut child = ok(
        Command::new(FAKE)
            .arg("--http")
            .stdout(Stdio::piped())
            .spawn(),
        "start the fake server",
    );
    let mut line = String::new();
    if let Some(out) = child.stdout.take() {
        ok(BufReader::new(out).read_line(&mut line), "read its port");
    }
    let port = line.trim().strip_prefix("PORT=").map(str::parse::<u16>);
    (HttpFake(child), ok(port.unwrap_or(Ok(0)), "parse the port"))
}

#[tokio::test]
async fn streamable_http_tools_are_offered_and_run_too() {
    let s = setup("mcp-it-http", 1).await;
    let (_server, port) = http_fake();
    let new = NewMcp {
        name: "web".to_owned(),
        transport: "http".to_owned(),
        command: String::new(),
        args: Vec::new(),
        env: json!({}),
        url: format!("http://127.0.0.1:{port}/mcp"),
        headers: json!({"X-Test": "1", "Authorization": {"secret": 4}}),
        enabled: true,
    };
    linked(&s, new).await;
    let tools = offered(&mcp(), &s).await;
    let echo = named(&tools, "mcp__web__echo");
    let out = run(&s, &echo, "c/1", json!({"text": "over http"})).await;
    assert_eq!(
        (out.is_error, out.text.as_str()),
        (false, "echo: over http")
    );
    let bad = NewMcp {
        url: "ftp://nope".into(),
        name: "bad".into(),
        ..stdio_row("bad", json!({}))
    };
    let bad = NewMcp {
        transport: "http".into(),
        ..bad
    };
    let row = s.db.add_mcp_server(bad).await.unwrap();
    assert_eq!(
        mcp().test(&s.db, &row).await.unwrap_err().code().0,
        "mcp_bad_config"
    );
}

#[tokio::test]
async fn forgetting_a_server_ends_its_connection_and_takes_back_its_tools() {
    let s = setup("mcp-it-forget", 1).await;
    let row = linked(&s, stdio_row("fake", json!({}))).await;
    let m = mcp();
    assert!(!offered(&m, &s).await.is_empty());
    m.forget(row.id).await;
    assert!(m.find("mcp__fake__echo").is_none());
    assert!(!m.status(row.id).await.connected);
    assert!(
        !offered(&m, &s).await.is_empty(),
        "connects again when needed"
    );
}
