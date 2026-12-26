//! Helpers of a Bot in a project, in real turns.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use anybot_provider::Request;
use anybot_tools::{BoxFuture, Copies, LentCopy, ToolOutput, Toolbox};
use serde_json::{Value, json};

use super::tests::{last, sys};
use crate::agent::lock;
use crate::test_support::build;
use crate::test_support::lp::L;
use crate::test_support::scripted::{Probe, Reply, Scripted, results_in};

/// Copies that are plain folders; `fits` says whether changes can come back.
#[derive(Debug)]
struct Plain {
    at: PathBuf,
    fits: bool,
}

struct One(PathBuf, bool);

impl Copies for Plain {
    fn lend<'a>(&'a self, _: &'a Path) -> BoxFuture<'a, Result<Box<dyn LentCopy>, String>> {
        std::fs::create_dir_all(&self.at).unwrap();
        let one = One(self.at.clone(), self.fits);
        Box::pin(async move { Ok(Box::new(one) as Box<dyn LentCopy>) })
    }
}

impl LentCopy for One {
    fn dir(&self) -> &Path {
        &self.0
    }
    fn bring_back<'a>(&'a self, dir: &'a Path) -> BoxFuture<'a, Result<Vec<PathBuf>, String>> {
        Box::pin(async move {
            if !self.1 {
                return Err("conflict".into());
            }
            std::fs::copy(self.0.join("a.rs"), dir.join("a.rs")).unwrap();
            Ok(vec![dir.join("a.rs")])
        })
    }
}

/// A Bot in the project `dir`, with files it can read and change, whose helpers' copies are at `copy`.
async fn in_project(
    name: &str,
    fits: bool,
    rule: impl Fn(&Request) -> Reply + Send + Sync + 'static,
) -> (L, PathBuf, PathBuf) {
    let base = anybot_store::scratch::path("helpers", name);
    let (dir, copy) = (base.join("app"), base.join("copy"));
    std::fs::create_dir_all(&dir).unwrap();
    let dir = dir.canonicalize().unwrap();
    std::fs::write(dir.join("a.rs"), "old").unwrap();
    let to = copy.clone();
    let tools = [
        Probe::in_category("read_file", "files"),
        Probe::new("edit_file", move |_| {
            std::fs::write(to.join("a.rs"), "new").unwrap();
            ToolOutput::ok("ok")
        }),
    ];
    let mut tb = Toolbox::empty()
        .with_gate(Arc::new(anybot_tools::test_support::AllowAll))
        .with_copies(Arc::new(Plain {
            at: copy.clone(),
            fits,
        }));
    for t in tools {
        tb.register(t);
    }
    let gw = Scripted::new(rule);
    let (db, agent, bot, _) = build(name, 1, gw.clone(), tb).await;
    let on = anybot_store::Target::Bot(bot);
    db.set_setting("bot.tools.files", on, json!(true), "test")
        .await
        .unwrap();
    let t = db.create_project_thread(bot, dir.display().to_string());
    let thread = t.await.unwrap().unwrap().id;
    let l = L {
        db,
        agent,
        bot,
        thread,
        gw,
    };
    (l, dir, copy)
}

fn tools_of(r: &Request) -> Vec<&str> {
    r.tools.iter().map(|t| t.name.as_str()).collect()
}

fn is_helper(r: &Request) -> bool {
    r.messages
        .iter()
        .any(|m| m.text_joined().contains("你是分身"))
}

fn send(n: usize, work: bool) -> Reply {
    let calls: Vec<(String, Value)> = (0..n)
        .map(|i| {
            let ask = json!({ "bot": "自己", "question": format!("第{i}件"), "work": work });
            (format!("h{i}"), ask)
        })
        .collect();
    let calls: Vec<(&str, &str, Value)> = calls
        .iter()
        .map(|(id, a)| (id.as_str(), "ask_bot", a.clone()))
        .collect();
    Reply::calls(&calls)
}

async fn ask(l: &L) -> Vec<Value> {
    l.say("m", "看一下").await;
    tokio::time::timeout(Duration::from_secs(20), l.wait("turn.ended", 1))
        .await
        .expect("it ends");
    let done = l.bodies("tool.finished").await;
    done.into_iter()
        .filter(|d| d["name"] == "ask_bot")
        .collect()
}

// INV-help-1
#[tokio::test]
async fn a_helper_that_only_looks_is_shown_no_tool_that_acts_and_runs_none() {
    let rule = |r: &Request| {
        if !is_helper(r) {
            return match results_in(r) {
                0 => send(1, false),
                _ => Reply::text("好"),
            };
        }
        assert_eq!(tools_of(r), ["read_file"]);
        match results_in(r) {
            // it was not offered: a model may name it all the same
            0 => Reply::calls(&[("e", "edit_file", json!({ "path": "a.rs" }))]),
            _ => Reply::text("在 a.rs:1"),
        }
    };
    let (l, dir, copy) = in_project("look", true, rule).await;
    let done = ask(&l).await;
    assert_eq!(done[0]["outcome"], "done", "{done:?}");
    assert_eq!(done[0]["text"], "在 a.rs:1");
    assert_eq!(done[0]["detail"]["helper"], "look");
    assert!(!copy.exists());
    let id = done[0]["detail"]["thread_id"].as_i64().unwrap();
    let t = l.db.get_thread(id).await.unwrap().unwrap();
    assert_eq!(t.project_dir, Some(dir.display().to_string()));
    assert!(t.archived_ms.is_some(), "it does not fill the list");
}

/// More helpers than the Bot may have conversations running, and than work at once.
#[tokio::test]
async fn many_helpers_run_beside_each_other_and_none_waits_for_ever() {
    let rule = |r: &Request| {
        if is_helper(r) {
            assert!(!last(r).contains("看一下"));
            return Reply::text("查到了");
        }
        match results_in(r) {
            0 => send(7, false),
            _ => Reply::text("好"),
        }
    };
    let (l, ..) = in_project("many", true, rule).await;
    l.tune(|t| t.max_threads = 1);
    let done = ask(&l).await;
    assert_eq!(done.len(), 7);
    assert!(done.iter().all(|d| d["text"] == "查到了"), "{done:?}");
    assert_eq!(
        l.agent.inner.helpers.available_permits(),
        super::MAX_HELPERS
    );
    assert!(lock(&l.agent.inner.slots).len() <= 1);
}

fn works(r: &Request) -> Reply {
    if !is_helper(r) {
        return match results_in(r) {
            0 => send(1, true),
            _ => Reply::text("好"),
        };
    }
    assert!(!tools_of(r).contains(&"ask_bot"), "helpers have no helpers");
    match results_in(r) {
        0 => Reply::calls(&[("e", "edit_file", json!({ "path": "a.rs" }))]),
        _ => Reply::text("改好了"),
    }
}

// INV-help-2
#[tokio::test]
async fn what_a_helper_changed_comes_into_the_project_and_is_named() {
    let (l, dir, _) = in_project("work", true, works).await;
    let done = ask(&l).await;
    let text = done[0]["text"].as_str().unwrap();
    assert!(
        text.contains("改好了") && text.contains("沒有 commit：a.rs"),
        "{text}"
    );
    assert_eq!(
        done[0]["detail"]["brought"],
        json!([dir.join("a.rs").display().to_string()])
    );
    assert_eq!(std::fs::read_to_string(dir.join("a.rs")).unwrap(), "new");
    let id = done[0]["detail"]["thread_id"].as_i64().unwrap();
    let at = l.db.thread_project(id).await.unwrap();
    assert_eq!(at, Some(dir.display().to_string()), "its copy is gone");
}

// INV-help-2
#[tokio::test]
async fn changes_that_do_not_fit_stay_in_the_copy_and_the_bot_is_told_where() {
    let (l, dir, copy) = in_project("clash", false, works).await;
    let done = ask(&l).await;
    assert_eq!(done[0]["outcome"], "failed");
    let text = done[0]["text"].as_str().unwrap();
    assert!(text.contains(&copy.display().to_string()), "{text}");
    assert_eq!(std::fs::read_to_string(dir.join("a.rs")).unwrap(), "old");
}

#[tokio::test]
async fn outside_a_project_a_bot_alone_has_nobody_to_ask() {
    let rule = |r: &Request| {
        assert!(!tools_of(r).contains(&"ask_bot"));
        assert!(!sys(r).contains("分身"));
        Reply::text("好")
    };
    let (mut l, ..) = in_project("none", true, rule).await;
    l.thread = l.db.create_thread(l.bot).await.unwrap().unwrap().id;
    assert!(ask(&l).await.is_empty());
}
