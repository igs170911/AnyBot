//! The person's command after changes (INV-after-1) and the look at a changed page (INV-after-2).

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use anybot_provider::Role;
use anybot_tools::{BoxFuture, Gate, GateCall, Permit, ToolOutput, Verdict};
use proptest::prelude::*;
use serde_json::{Value, json};

use super::*;
use crate::test_support::lp::{L, lp};
use crate::test_support::scripted::{Probe, Reply, all_text, results_in};

const COMMAND: &str = "npm test";
type Step = (&'static str, Value);

/// The person says no to every command.
struct NoCommands;

impl Gate for NoCommands {
    fn check<'a>(&'a self, c: &'a GateCall) -> BoxFuture<'a, Verdict> {
        Box::pin(async move {
            if c.tool == "shell" {
                Verdict::Deny("no".into())
            } else {
                Verdict::Allow(Permit::unchecked())
            }
        })
    }
}

/// The Bot makes the calls `first`, says it is done, and after each reminder makes the next of
/// `then`. The project's command fails the first `bad` times.
async fn turn(name: &str, bad: usize, first: &[Step], then: &[Step], gate: bool) -> L {
    let dir = anybot_store::scratch::path("agent-tests", &format!("work-{name}"));
    std::fs::create_dir_all(&dir).unwrap();
    let ran = AtomicUsize::new(0);
    let shell = Probe::new("shell", move |args| {
        if args["command"] == COMMAND && ran.fetch_add(1, Ordering::SeqCst) < bad {
            ToolOutput::error("exit code 1\n1 failing: adds up")
        } else {
            ToolOutput::ok("fine")
        }
    });
    let (first, then) = (first.to_vec(), then.to_vec());
    let tools: Vec<Arc<dyn anybot_tools::Tool>> =
        vec![Probe::ok("edit_file"), shell, Probe::ok("browser")];
    let gate = gate.then(|| Arc::new(NoCommands) as Arc<dyn Gate>);
    let mut l = lp(&format!("work-{name}"), tools, gate, move |r| {
        let done = results_in(r);
        let told = all_text(r, Role::User).matches("系統提醒").count();
        let mut steps = first.iter().chain(then.iter().take(told));
        match steps.nth(done).cloned() {
            Some((tool, mut args)) => {
                // no two calls are the same
                args["n"] = json!(done);
                Reply::calls(&[(format!("c{done}").as_str(), tool, args)])
            }
            None => Reply::text("做好了"),
        }
    })
    .await;
    let dir = std::fs::canonicalize(dir).unwrap().display().to_string();
    let set = l.db.set_project_check(dir.clone(), COMMAND.into());
    set.await.unwrap();
    let t = l.db.create_project_thread(l.bot, dir).await.unwrap();
    l.thread = t.unwrap().id;
    l.say("m", "改一下").await;
    l.wait("turn.ended", 1).await;
    l
}

fn edit(path: &str) -> Step {
    ("edit_file", json!({ "path": path }))
}

async fn commands(l: &L) -> usize {
    let calls = l.bodies("tool.call").await;
    let ours = |c: &&Value| c["id"].as_str().unwrap().starts_with(CALL);
    calls.iter().filter(ours).count()
}

async fn hints(l: &L, word: &str) -> usize {
    let hints = l.bodies("loop.hint").await;
    let has = |h: &&Value| h["text"].as_str().unwrap().contains(word);
    hints.iter().filter(has).count()
}

// INV-after-1
#[tokio::test]
async fn a_failing_command_sends_the_bot_back_until_it_passes() {
    let l = turn("back", 1, &[edit("a.py")], &[edit("a.py")], false).await;
    assert_eq!(commands(&l).await, 2);
    assert_eq!(hints(&l, "1 failing: adds up").await, 1);
    assert_eq!(l.ended().await["reason"], "done");
    l.say("m2", "好").await;
    l.wait("turn.ended", 2).await;
    for r in l.gw.requests() {
        assert!(!format!("{:?}", r.messages).contains(CALL));
    }
}

// INV-after-1
#[tokio::test]
async fn it_ends_after_a_few_tries_and_when_nothing_more_was_changed() {
    let again = vec![edit("a.py"); 9];
    let l = turn("rounds", 99, &[edit("a.py")], &again, false).await;
    assert_eq!(commands(&l).await, ROUNDS);
    let l = turn("gave-up", 99, &[edit("a.py")], &[], false).await;
    assert_eq!(commands(&l).await, 1);
    assert_eq!(l.ended().await["reason"], "done");
}

// INV-after-1
#[tokio::test]
async fn it_does_not_run_without_a_change_or_when_the_bot_just_ran_it() {
    let own = ("shell", json!({ "command": COMMAND }));
    let l = turn("own", 0, &[edit("a.py"), own.clone()], &[], false).await;
    assert_eq!(commands(&l).await, 0);
    let l = turn("before", 0, &[own, edit("a.py")], &[], false).await;
    assert_eq!(commands(&l).await, 1);
    let look = ("shell", json!({ "command": "ls" }));
    let l = turn("look", 0, &[look], &[], false).await;
    assert_eq!(commands(&l).await, 0);
}

// INV-after-1
#[tokio::test]
async fn a_no_from_the_person_is_not_a_failure_to_mend() {
    let l = turn("no", 0, &[edit("a.py")], &[edit("a.py")], true).await;
    assert_eq!(commands(&l).await, 1);
    assert_eq!(hints(&l, "沒過").await, 0);
}

// INV-after-2
#[tokio::test]
async fn a_changed_page_nobody_opened_is_looked_at_once() {
    let look = ("browser", json!({ "action": "open" }));
    let l = turn(
        "page",
        0,
        &[edit("a.css")],
        std::slice::from_ref(&look),
        false,
    )
    .await;
    assert_eq!(hints(&l, "a.css").await, 1);
    let l = turn("page-lazy", 0, &[edit("a.css")], &[], false).await;
    assert_eq!(hints(&l, "a.css").await, 1);
    let l = turn("page-seen", 0, &[edit("a.css"), look], &[], false).await;
    assert_eq!(hints(&l, "a.css").await, 0);
    let l = turn("page-none", 0, &[edit("a.py")], &[], false).await;
    assert_eq!(hints(&l, "browser").await, 0);
}

// INV-type-1
#[test]
fn what_a_helper_brought_back_is_checked_once_like_the_bots_own_edits() {
    let body = json!({ "id": "h", "name": "ask_bot", "outcome": "done", "detail": { "brought": ["/p/a.rs"] } });
    let ran = json!({ "id": format!("{CALL}1-1"), "name": "shell", "outcome": "done" });
    let event = |seq, body: &Value| Event {
        seq,
        at_ms: 0,
        data: anybot_store::NewEvent::new("tool.finished", "bot", body.to_string()),
    };
    let after = |checked: Option<u64>| {
        let mut events = vec![event(5, &body)];
        events.extend(checked.map(|at| event(at, &ran)));
        let work = Work {
            runs: super::super::runs::runs_of(&events),
            events,
            dir: "/p".into(),
            home: "/home/me".into(),
        };
        work.since(CALL).files
    };
    assert_eq!(after(None), [PathBuf::from("/p/a.rs")]);
    assert_eq!(after(Some(4)).len(), 1);
    assert!(after(Some(6)).is_empty());
}

// INV-after-2
#[test]
fn a_page_that_was_looked_at_is_not_asked_about_again() {
    let run = |seq, name: &str, args: Value| {
        let of = |kind: &str, body: Value| Event {
            seq,
            at_ms: 0,
            data: anybot_store::NewEvent::new(kind, "bot", body.to_string()),
        };
        let id = format!("c{seq}");
        let mut done = of(
            "tool.finished",
            json!({ "id": id, "name": name, "outcome": "done" }),
        );
        done.seq += 1;
        [
            of("tool.call", json!({ "id": id, "name": name, "args": args })),
            done,
        ]
    };
    let edit = |seq, path| run(seq, "edit_file", json!({ "path": path }));
    let look = run(30, "browser", json!({ "action": "open" }));
    let events = [
        edit(10, "a.css"),
        edit(20, "a.py"),
        look,
        edit(40, "b.html"),
    ]
    .concat();
    let mut runs = super::super::runs::runs_of(&events);
    leave_out_seen_pages(&mut runs);
    let left: Vec<_> = runs.iter().filter_map(|r| r.path.as_deref()).collect();
    assert_eq!(left, ["a.py", "b.html"]);
}

#[test]
fn only_what_shows_on_a_page_counts_as_one() {
    for yes in ["a/B.tsx", "x.CSS", "index.html"] {
        assert!(is_page(Path::new(yes)), "{yes}");
    }
    for no in ["a.ts", "B.test.tsx", "css", "a.stories.tsx", ""] {
        assert!(!is_page(Path::new(no)), "{no}");
    }
}

proptest! {
    #[test]
    fn what_is_told_of_the_output_is_short_and_keeps_both_ends(text in "(?s).{0,6000}", end in "[a-z]{1,40}") {
        let text = format!("exit code 1\n{text}\n{end}");
        let got = end_of(&text);
        prop_assert!(got.chars().count() <= SAID_CHARS + 210);
        prop_assert!(got.starts_with("exit code 1"));
        prop_assert!(got.ends_with(&end));
    }
}
