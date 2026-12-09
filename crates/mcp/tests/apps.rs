//! MCP Apps against the fake MCP server: the extension is advertised, tools only a screen may call are not
//! offered, a call of a tool with a screen leaves its detail, and a screen reads its page and calls tools.

use std::sync::Arc;
use std::time::Duration;

use anybot_mcp::{Error, Mcp, Secrets};
use anybot_store::{Db, McpRow, NewMcp};
use anybot_tools::test_support::{AcceptAll, Setup, setup};
use anybot_tools::{BoxFuture, Tool, ToolSource};
use serde_json::{Value, json};

const FAKE: &str = env!("CARGO_BIN_EXE_fake_mcp_server");

struct NoSecrets;

impl Secrets for NoSecrets {
    fn reveal<'a>(&'a self, _db: &'a Db, _id: i64) -> BoxFuture<'a, Option<String>> {
        Box::pin(async { None })
    }
}

/// The value, or stop the test with `what` (helpers are not test functions to clippy, so no `unwrap`).
fn ok<T, E: std::fmt::Debug>(r: Result<T, E>, what: &str) -> T {
    match r {
        Ok(v) => v,
        Err(e) => unreachable!("{what}: {e:?}"),
    }
}

fn mcp() -> Mcp {
    Mcp::new(Arc::new(NoSecrets), Arc::new(AcceptAll)).with_pause(Duration::from_millis(20))
}

async fn linked(s: &Setup, name: &str) -> McpRow {
    let new = NewMcp {
        name: name.to_owned(),
        transport: "stdio".to_owned(),
        command: FAKE.to_owned(),
        args: Vec::new(),
        env: json!({}),
        url: String::new(),
        headers: json!({}),
        enabled: true,
    };
    let row = ok(s.db.add_mcp_server(new).await, "add the server");
    ok(
        s.db.set_mcp_server_bots(row.id, vec![s.bot]).await,
        "link it",
    );
    row
}

fn named(tools: &[Arc<dyn Tool>], name: &str) -> Arc<dyn Tool> {
    match tools.iter().find(|t| t.name() == name) {
        Some(t) => t.clone(),
        None => unreachable!("no tool {name}"),
    }
}

// the client says in initialize that it can show MCP Apps
#[tokio::test]
async fn the_ui_extension_is_advertised_in_initialize() {
    let s = setup("mcp-app-caps", 1).await;
    linked(&s, "fake").await;
    let m = mcp();
    let tools = m.tools_for(&s.db, s.bot).await;
    let (ctx, _stop) = s.ctx("c/caps");
    let out = named(&tools, "mcp__fake__client_caps")
        .run(json!({}), ctx)
        .await;
    let caps: Value = serde_json::from_str(&out.text).unwrap();
    assert_eq!(
        caps["extensions"]["io.modelcontextprotocol/ui"]["mimeTypes"],
        json!(["text/html;profile=mcp-app"])
    );
}

// a tool whose visibility lacks "model" is never offered to a Bot
#[tokio::test]
async fn tools_only_a_screen_may_call_are_not_offered() {
    let s = setup("mcp-app-visible", 1).await;
    linked(&s, "fake").await;
    let m = mcp();
    let names: Vec<String> = m
        .tools_for(&s.db, s.bot)
        .await
        .iter()
        .map(|t| t.name().to_owned())
        .collect();
    assert!(names.contains(&"mcp__fake__show_counter".to_owned()));
    assert!(names.contains(&"mcp__fake__tally".to_owned()));
    assert!(
        !names
            .iter()
            .any(|n| n.ends_with("__bump") || n.ends_with("__peek"))
    );
    assert!(m.find("mcp__fake__bump").is_none());
}

// the model gets the text; the detail carries the call and the result for the screen
#[tokio::test]
async fn a_call_of_a_tool_with_a_screen_leaves_its_detail() {
    let s = setup("mcp-app-detail", 1).await;
    let row = linked(&s, "fake").await;
    let m = mcp();
    let tools = m.tools_for(&s.db, s.bot).await;
    let (ctx, _stop) = s.ctx("c/show");
    let out = named(&tools, "mcp__fake__show_counter")
        .run(json!({"start": 5}), ctx)
        .await;
    assert_eq!(out.text, "count is 5");
    assert!(!out.text.contains("structuredContent"));
    let d = out.detail.unwrap();
    assert_eq!(d["kind"], "mcp_app");
    assert_eq!(d["server_id"], row.id);
    assert_eq!(d["server"], "fake");
    assert_eq!(d["tool"], "show_counter");
    assert_eq!(d["resource_uri"], "ui://counter/app.html");
    assert_eq!(d["args"], json!({"start": 5}));
    assert_eq!(d["result"]["structuredContent"]["count"], 5);
    // a plain tool leaves no such detail
    let (ctx, _stop) = s.ctx("c/echo");
    let plain = named(&tools, "mcp__fake__echo")
        .run(json!({"text": "x"}), ctx)
        .await;
    assert!(plain.detail.is_none());
}

// the page is read from the server; a screen calls what it may, and a change waits for the person's yes
#[tokio::test]
async fn a_screen_reads_its_page_and_calls_only_the_tools_it_may() {
    let s = setup("mcp-app-calls", 1).await;
    let row = linked(&s, "fake").await;
    let m = mcp();
    let page = m.page(&s.db, &row, "ui://counter/app.html").await.unwrap();
    assert!(page.html.contains("ui/initialize"));
    assert_eq!(page.prefers_border, Some(true));
    assert!(page.csp.is_null());
    let bad = m.page(&s.db, &row, "https://x/app.html").await;
    assert!(matches!(bad, Err(Error::BadUri(_))));
    let missing = m.page(&s.db, &row, "ui://nothing").await;
    assert!(matches!(missing, Err(Error::Connect(_) | Error::NoPage(_))));

    m.app_call(&s.db, &row, "show_counter", json!({"start": 2}), false)
        .await
        .unwrap();
    let peek = m
        .app_call(&s.db, &row, "peek", json!({}), false)
        .await
        .unwrap();
    assert_eq!(peek["structuredContent"]["count"], 2);
    let ask = m.app_call(&s.db, &row, "bump", json!({}), false).await;
    assert_eq!(ask, Err(Error::Confirm("bump".into())));
    let bumped = m
        .app_call(&s.db, &row, "bump", json!({}), true)
        .await
        .unwrap();
    assert_eq!(bumped["structuredContent"]["count"], 3);
    let model_only = m.app_call(&s.db, &row, "tally", json!({}), true).await;
    assert_eq!(model_only, Err(Error::NotForScreen("tally".into())));
    let unknown = m.app_call(&s.db, &row, "nope", json!({}), true).await;
    assert!(matches!(unknown, Err(Error::NotForScreen(_))));
    let entry = m
        .tool_entry(&s.db, &row, "show_counter")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(entry["_meta"]["ui"]["resourceUri"], "ui://counter/app.html");
    let read = m.read(&s.db, &row, "ui://counter/app.html").await.unwrap();
    assert_eq!(read["contents"][0]["mimeType"], "text/html;profile=mcp-app");
}
