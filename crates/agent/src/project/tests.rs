//! What a conversation in a project folder reads before it starts.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use anybot_provider::{Request, Role};
use anybot_tools::{BoxFuture, Gate, Verdict};
use proptest::prelude::*;

use super::*;
use crate::test_support::lp::{L, lp};
use crate::test_support::scripted::Reply;

fn folder(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = anybot_store::scratch::path("agent-project", name);
    for (rel, text) in files {
        let p = dir.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
    dir.canonicalize().unwrap()
}

async fn thread_in(l: &L, dir: &Path) -> Thread {
    let dir = dir.display().to_string();
    let t = l.db.create_project_thread(l.bot, dir).await.unwrap();
    t.unwrap()
}

/// The system message of a request, and the folder it names.
type Told = (String, Option<PathBuf>);

fn system(req: &Request) -> String {
    let m = req.messages.iter().find(|m| m.role == Role::System);
    format!("{:?}", m.unwrap().content)
}

// INV-work-1
#[tokio::test]
async fn a_turn_in_a_project_works_there_and_reads_its_instructions() {
    let dir = folder(
        "turn",
        &[
            ("CLAUDE.md", "@AGENTS.md\n@docs/more.md\n"),
            ("AGENTS.md", "tabs, never spaces"),
            ("docs/more.md", "run make test"),
        ],
    );
    let seen: Arc<Mutex<Vec<Told>>> = Arc::default();
    let keep = seen.clone();
    let l = lp("project-turn", vec![], None, move |req| {
        keep.lock().unwrap().push((system(req), req.cwd.clone()));
        Reply::text("ok")
    })
    .await;
    let t = thread_in(&l, &dir).await;
    let queue = crate::SendMode::Queue;
    l.agent
        .send(t.id, "c1".into(), "go".into(), queue)
        .await
        .unwrap();
    crate::test_support::wait_for(&l.db, t.id, "turn.ended", 1).await;
    l.say("c2", "go").await;
    l.wait("turn.ended", 1).await;
    let seen = seen.lock().unwrap();
    let (inside, cwd) = seen.iter().find(|s| s.0.contains("tabs, never")).unwrap();
    assert_eq!(cwd.as_deref(), Some(dir.as_path()));
    assert_eq!(inside.matches("tabs, never spaces").count(), 1, "{inside}");
    assert!(inside.contains("run make test") && inside.contains("edit_file"));
    assert!(!inside.contains("ab-grid"), "no drawing in a project");
    // the words of the trade are the matter here: the rule about plain words gives way to them
    assert!(inside.contains("說白話,不用術語"), "{inside}");
    assert!(inside.contains("術語和程式裡的名稱照用"), "{inside}");
    // a plain conversation of the same Bot has none of it
    let (plain, _) = seen.iter().find(|s| s.0.contains("ab-grid")).unwrap();
    assert!(!plain.contains("tabs, never spaces"));
    assert!(plain.contains("說白話,不用術語") && !plain.contains("照用"));
}

#[tokio::test]
async fn files_outside_the_project_do_not_come_in() {
    let secret = folder("outside", &[("key.md", "TOPSECRET")]);
    let up = format!(
        "@../{}/key.md\n@{}/key.md\nmine",
        secret.file_name().unwrap().display(),
        secret.display()
    );
    let dir = folder("outside-in", &[("AGENTS.md", up.as_str())]);
    #[cfg(unix)]
    std::os::unix::fs::symlink(secret.join("key.md"), dir.join("CLAUDE.md")).unwrap();
    let l = lp("project-outside", vec![], None, |_| Reply::text("ok")).await;
    let t = thread_in(&l, &dir).await;
    let s = section(&l.agent, &t, l.bot).await;
    assert!(s.contains("mine") && !s.contains("TOPSECRET"), "{s}");
}

#[tokio::test]
async fn too_long_a_file_is_cut_and_says_so() {
    let long = "字".repeat(MAX_CHARS + 10);
    let dir = folder("long", &[("AGENTS.md", &long), ("CLAUDE.md", "LATER")]);
    let l = lp("project-long", vec![], None, |_| Reply::text("ok")).await;
    let t = thread_in(&l, &dir).await;
    let s = section(&l.agent, &t, l.bot).await;
    assert_eq!(s.matches('字').count(), MAX_CHARS);
    assert!(s.contains(&words::cut("AGENTS.md")) && !s.contains("LATER"));
}

/// Blocks reading the file named `CLAUDE.md`.
struct Shut;

impl Gate for Shut {
    fn check<'a>(&'a self, _: &'a GateCall) -> BoxFuture<'a, Verdict> {
        Box::pin(async { Verdict::Deny("no".into()) })
    }

    fn would_block<'a>(&'a self, c: &'a GateCall) -> BoxFuture<'a, bool> {
        let shut = c.tool == "read_file" && c.args["path"].as_str().unwrap().ends_with("CLAUDE.md");
        Box::pin(async move { shut })
    }
}

#[tokio::test]
async fn a_file_the_rules_close_is_left_out() {
    let dir = folder("shut", &[("AGENTS.md", "open"), ("CLAUDE.md", "CLOSED")]);
    let l = lp("project-shut", vec![], Some(Arc::new(Shut)), |_| {
        Reply::text("ok")
    })
    .await;
    let t = thread_in(&l, &dir).await;
    let s = section(&l.agent, &t, l.bot).await;
    assert!(s.contains("open") && !s.contains("CLOSED"), "{s}");
}

#[test]
fn only_a_line_of_its_own_names_a_file() {
    let (text, named) = without_imports("a @b.md\n@c.md\n```\n@d.md\n```\n@e f\n@");
    assert_eq!(named, ["c.md"]);
    assert_eq!(text, "a @b.md\n```\n@d.md\n```\n@e f\n@");
}

proptest! {
    // no line is lost: each is either kept or names a file
    #[test]
    fn every_line_is_kept_or_named(lines in prop::collection::vec("[@a-z` ]{0,6}", 0..12)) {
        let text = lines.join("\n");
        let (kept, named) = without_imports(&text);
        let kept = if kept.is_empty() { 0 } else { kept.lines().count() };
        prop_assert!(kept + named.len() <= text.lines().count());
        for n in &named {
            let line = format!("@{n}");
            prop_assert!(lines.iter().any(|l| l.trim() == line));
        }
    }
}

#[tokio::test]
async fn a_copy_of_the_project_says_it_is_one_and_where_the_first_is() {
    let dir = folder(
        "copy",
        &[("app/a.txt", ""), ("app-1/.git", ""), ("app-1/a.txt", "")],
    );
    let (main, copy) = (dir.join("app"), dir.join("app-1"));
    let git = main.join(".git/worktrees/app-1");
    std::fs::write(copy.join(".git"), format!("gitdir: {}\n", git.display())).unwrap();
    let l = lp("project-copy", vec![], None, |_| Reply::text("ok")).await;
    let t = thread_in(&l, &copy).await;
    let said = section(&l.agent, &t, l.bot).await;
    let from = format!("原本那份在 {}，", main.display());
    assert!(said.contains(&from), "{said}");
    let t = thread_in(&l, &main).await;
    assert!(!section(&l.agent, &t, l.bot).await.contains("原本那份"));
}
