//! Tests of the MCP server table and its Bot links.

use serde_json::json;

use super::*;
use crate::test_support::temp_dir;

fn stdio(name: &str) -> NewMcp {
    NewMcp {
        name: name.to_owned(),
        transport: "stdio".to_owned(),
        command: "/bin/server".to_owned(),
        args: vec!["--x".to_owned(), "a b".to_owned()],
        env: json!({"KEY": {"secret": 4}, "PLAIN": "1"}),
        url: String::new(),
        headers: json!({}),
        enabled: true,
    }
}

#[tokio::test]
async fn a_server_is_stored_with_its_args_env_and_secret_references() {
    let db = Db::open(&temp_dir("mcp-add")).unwrap();
    let row = db.add_mcp_server(stdio("notes")).await.unwrap();
    assert_eq!(row.args, vec!["--x", "a b"]);
    assert_eq!(row.env["KEY"]["secret"], 4);
    assert!(row.enabled);
    let again = db.get_mcp_server(row.id).await.unwrap().unwrap();
    assert_eq!(again, row);
    assert!(db.get_mcp_server(999).await.unwrap().is_none());
    let err = db.add_mcp_server(stdio("notes")).await.unwrap_err();
    assert!(matches!(err, Error::McpNameTaken(n) if n == "notes"));
}

#[tokio::test]
async fn a_patch_changes_only_what_it_names() {
    let db = Db::open(&temp_dir("mcp-patch")).unwrap();
    let a = db.add_mcp_server(stdio("a")).await.unwrap();
    db.add_mcp_server(stdio("b")).await.unwrap();
    let patch = McpPatch {
        enabled: Some(false),
        url: Some("http://x".to_owned()),
        ..McpPatch::default()
    };
    assert!(db.update_mcp_server(a.id, patch).await.unwrap());
    let now = db.get_mcp_server(a.id).await.unwrap().unwrap();
    assert!(!now.enabled && now.url == "http://x" && now.command == "/bin/server");
    let clash = McpPatch {
        name: Some("b".to_owned()),
        ..McpPatch::default()
    };
    assert!(db.update_mcp_server(a.id, clash).await.is_err());
    assert!(!db.update_mcp_server(77, McpPatch::default()).await.unwrap());
}

#[tokio::test]
async fn a_bot_gets_only_enabled_servers_it_is_linked_to() {
    let db = Db::open(&temp_dir("mcp-bots")).unwrap();
    let a = db.add_mcp_server(stdio("a")).await.unwrap();
    let b = db.add_mcp_server(stdio("b")).await.unwrap();
    assert!(db.set_mcp_server_bots(a.id, vec![1, 2, 2]).await.unwrap());
    assert!(db.set_mcp_server_bots(b.id, vec![2]).await.unwrap());
    assert!(!db.set_mcp_server_bots(55, vec![1]).await.unwrap());
    assert_eq!(db.mcp_server_bots(a.id).await.unwrap(), vec![1, 2]);
    let names = |v: Vec<McpRow>| v.into_iter().map(|r| r.name).collect::<Vec<_>>();
    assert_eq!(names(db.mcp_servers_for_bot(1).await.unwrap()), vec!["a"]);
    assert_eq!(
        names(db.mcp_servers_for_bot(2).await.unwrap()),
        vec!["a", "b"]
    );
    let off = McpPatch {
        enabled: Some(false),
        ..McpPatch::default()
    };
    db.update_mcp_server(a.id, off).await.unwrap();
    assert_eq!(names(db.mcp_servers_for_bot(2).await.unwrap()), vec!["b"]);
    assert_eq!(db.mcp_links().await.unwrap().len(), 3);
    assert!(db.set_mcp_server_bots(a.id, vec![]).await.unwrap());
    assert!(db.mcp_server_bots(a.id).await.unwrap().is_empty());
}

#[tokio::test]
async fn deleting_a_server_removes_its_links() {
    let db = Db::open(&temp_dir("mcp-delete")).unwrap();
    let a = db.add_mcp_server(stdio("a")).await.unwrap();
    db.set_mcp_server_bots(a.id, vec![1]).await.unwrap();
    assert!(db.delete_mcp_server(a.id).await.unwrap());
    assert!(!db.delete_mcp_server(a.id).await.unwrap());
    assert!(db.mcp_links().await.unwrap().is_empty());
    assert!(db.list_mcp_servers().await.unwrap().is_empty());
}
