//! A file an external agent changed itself shows as the same `diff` step
//! detail the edit tool gives, once the agent reports the call done.

use std::sync::Arc;

use anybot_provider::FileEdit;
use serde_json::{Value, json};

use crate::projection::Item;
use crate::test_support::lp::{L, lp};
use crate::test_support::scripted::{Ask, Reply};
use anybot_tools::{BoxFuture, Gate, GateCall, Permit, Verdict};

struct Open;

impl Gate for Open {
    fn check<'a>(&'a self, _c: &'a GateCall) -> BoxFuture<'a, Verdict> {
        Box::pin(async { Verdict::Allow(Permit::unchecked()) })
    }
}

async fn work(l: &L) -> String {
    let home = std::env::home_dir().unwrap();
    anybot_tools::paths::work_dir(&l.db, l.bot, None, &home)
        .await
        .display()
        .to_string()
}

/// The detail of each `edit_file` step of the turn, and its state.
async fn edits(l: &L) -> Vec<(String, Option<Value>)> {
    let page = l.agent.messages(l.thread, None, 50).await.unwrap();
    page.items
        .into_iter()
        .find_map(|i| match i {
            Item::Bot { looped, .. } => Some(
                looped
                    .steps
                    .into_iter()
                    .map(|s| (s.state, s.detail))
                    .collect(),
            ),
            _ => None,
        })
        .unwrap_or_default()
}

fn edit(path: String, created: bool, change: Option<(&str, &str)>) -> FileEdit {
    FileEdit {
        path,
        created,
        change: change.map(|(o, n)| (o.to_owned(), n.to_owned())),
    }
}

/// One turn in which the agent edits a file and reports it; `outside` puts the
/// file out of the Bot's work folder.
async fn run(name: &str, ok: bool, outside: bool) -> Vec<(String, Option<Value>)> {
    // the work folder is only known once the Bot exists: the script reads it from a cell
    let cell = Arc::new(std::sync::Mutex::new(String::new()));
    let seen = cell.clone();
    let l = lp(name, vec![], Some(Arc::new(Open)), move |_| {
        let work = seen.lock().unwrap().clone();
        let p = if outside {
            "/elsewhere/b.md".to_owned()
        } else {
            format!("{work}/sub/a.md")
        };
        Reply::text("done").asking(vec![Ask::Edited(
            json!({ "path": p }),
            ok,
            edit(p, true, Some(("", "hello\n"))),
        )])
    })
    .await;
    *cell.lock().unwrap() = work(&l).await;
    l.say("c1", "go").await;
    l.wait("turn.ended", 1).await;
    edits(&l).await
}

// INV-tool-3
#[tokio::test]
async fn a_file_the_agent_changed_and_reported_done_has_a_diff_with_a_relative_path() {
    let got = run("acp-edit-done", true, false).await;
    let (state, detail) = got.first().cloned().unwrap_or_default();
    assert_eq!(state, "done");
    let d = detail.unwrap_or_default();
    assert_eq!(d["kind"], "diff");
    assert_eq!(d["path"], "sub/a.md");
    assert_eq!(d["created"], true);
    assert!(d["diff"].as_str().unwrap_or_default().contains("+hello"));
}

// INV-tool-3
#[tokio::test]
async fn a_failed_edit_has_no_detail() {
    let got = run("acp-edit-failed", false, false).await;
    let (state, detail) = got.first().cloned().unwrap_or_default();
    assert_eq!(state, "failed");
    assert!(detail.is_none());
}

#[tokio::test]
async fn a_file_outside_the_work_folder_keeps_its_full_path() {
    let got = run("acp-edit-outside", true, true).await;
    let d = got.first().and_then(|(_, d)| d.clone()).unwrap_or_default();
    assert_eq!(d["path"], "/elsewhere/b.md");
}
