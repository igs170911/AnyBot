//! A Bot that says it is done is told the type errors it left (INV-type-1).

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use anybot_provider::Role;
use anybot_tools::{BoxFuture, Gate, GateCall, Permit, Tool, ToolOutput, Verdict};
use serde_json::{Value, json};

use crate::project::TYPECHECK;
use crate::test_support::lp::{L, lp};
use crate::test_support::scripted::{Probe, Reply, all_text, results_in};

/// Lets everything through, but would ask about commands.
struct WouldAsk;

impl Gate for WouldAsk {
    fn check<'a>(&'a self, _: &'a GateCall) -> BoxFuture<'a, Verdict> {
        Box::pin(async { Verdict::Allow(Permit::unchecked()) })
    }
    fn would_allow<'a>(&'a self, c: &'a GateCall) -> BoxFuture<'a, bool> {
        Box::pin(async move { c.tool != "shell" })
    }
}

const WRONG: &str = "exit code 101\nsrc/a.rs:1:5: error[E0308]: mismatched types";

/// The Bot edits `src/a.rs`, makes `more` calls, then says it is done; the checker fails the first
/// `bad` times. After each hint it edits again.
async fn turn(
    name: &str,
    bad: usize,
    more: &[(&'static str, Value)],
    gate: Option<Arc<dyn Gate>>,
) -> L {
    let dir = anybot_store::scratch::path("agent-tests", &format!("types-{name}"));
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(dir.join("Cargo.toml"), "").unwrap();
    let ran = AtomicUsize::new(0);
    let shell: Arc<dyn Tool> = Probe::new("shell", move |args| {
        let checks = args["command"]
            .as_str()
            .unwrap()
            .starts_with("cargo check --quiet");
        if checks && ran.fetch_add(1, Ordering::SeqCst) < bad {
            ToolOutput::error(WRONG)
        } else {
            ToolOutput::ok("fine")
        }
    });
    let mut steps = vec![("edit_file", json!({ "path": "src/a.rs" }))];
    steps.extend(more.iter().cloned());
    let mut l = lp(
        &format!("types-{name}"),
        vec![Probe::ok("edit_file"), shell],
        gate,
        move |r| {
            let (told, done) = (
                all_text(r, Role::User).matches("自動檢查").count(),
                results_in(r),
            );
            let next = steps.get(done).filter(|_| told == 0).cloned();
            let again = (done < steps.len() + told).then(|| steps[0].clone());
            match next.or(again) {
                Some((tool, mut args)) => {
                    // no two edits are the same
                    args["new"] = json!(done);
                    Reply::calls(&[(format!("c{done}").as_str(), tool, args)])
                }
                None => Reply::text("做好了"),
            }
        },
    )
    .await;
    let dir = std::fs::canonicalize(dir).unwrap().display().to_string();
    let t = l.db.create_project_thread(l.bot, dir).await.unwrap();
    l.thread = t.unwrap().id;
    l.say("m", "改一下").await;
    l.wait("turn.ended", 1).await;
    l
}

/// The checks that ran on their own.
async fn checks(l: &L) -> usize {
    let calls = l.bodies("tool.call").await;
    calls
        .iter()
        .filter(|c| c["id"].as_str().unwrap().starts_with(TYPECHECK))
        .count()
}

fn told(hints: &[Value]) -> usize {
    hints
        .iter()
        .filter(|h| h["text"].as_str().unwrap().contains("mismatched types"))
        .count()
}

// INV-type-1
#[tokio::test]
async fn errors_send_it_back_and_a_clean_check_lets_it_end() {
    let l = turn("back", 1, &[], None).await;
    assert_eq!(checks(&l).await, 2);
    assert_eq!(told(&l.bodies("loop.hint").await), 1);
    assert_eq!(l.ended().await["reason"], "done");
    // the model never sees a result it did not ask for
    l.say("m2", "好").await;
    l.wait("turn.ended", 2).await;
    for r in l.gw.requests() {
        assert!(!format!("{:?}", r.messages).contains(TYPECHECK));
    }
}

// INV-type-1
#[tokio::test]
async fn it_is_sent_back_a_few_times_at_most() {
    let l = turn("rounds", 99, &[], None).await;
    assert_eq!(checks(&l).await, super::ROUNDS);
    assert_eq!(l.ended().await["reason"], "done");
}

#[tokio::test]
async fn nothing_runs_that_would_be_asked_or_was_just_done() {
    let l = turn("ask", 99, &[], Some(Arc::new(WouldAsk))).await;
    assert_eq!(checks(&l).await, 0);
    let own = [("shell", json!({ "command": "cargo test" }))];
    let l = turn("own", 99, &own, None).await;
    assert_eq!(checks(&l).await, 0);
    let other = [("shell", json!({ "command": "ls" }))];
    let l = turn("other", 0, &other, None).await;
    assert_eq!(checks(&l).await, 1);
}

// INV-type-1
#[test]
fn what_a_helper_brought_back_is_checked_once_like_the_bots_own_edits() {
    let body = json!({ "id": "h", "name": "ask_bot", "detail": { "brought": ["/p/a.rs"] } });
    let event = anybot_store::Event {
        seq: 5,
        at_ms: 0,
        data: anybot_store::NewEvent::new("tool.finished", "bot", body.to_string()),
    };
    let files = |last| super::brought(std::slice::from_ref(&event), last);
    assert_eq!(files(None), [(5, "/p/a.rs".into())]);
    assert_eq!(files(Some(4)).len(), 1);
    assert!(files(Some(5)).is_empty());
}
