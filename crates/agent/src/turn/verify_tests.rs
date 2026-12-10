//! Tests of the independent check of a goal and of /check: a failed check sends its gaps back and opens the
//! goal again, a pass ends the turn and marks the goal, the check only looks, and it stops after a few rounds.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use anybot_provider::{Request, Role};
use serde_json::{Value, json};

use crate::test_support::lp::{L, lp};
use crate::test_support::scripted::{Probe, Reply, all_text, is_verify, results_in};

fn notes_tool() -> Arc<dyn anybot_tools::Tool> {
    anybot_tools::builtin_tools()
        .into_iter()
        .find(|t| t.name() == "work_notes")
        .unwrap()
}

const OPEN: &str = "- [ ] 目標：簡介改好\n- [ ] 驗收：IG 截圖是新簡介\n- [ ] 改簡介";
const TICKED: &str = "- [x] 目標：簡介改好\n- [ ] 驗收：IG 截圖是新簡介\n- [x] 改簡介";

const FAIL: &str = "{\"passed\": false, \"gaps\": [\"沒有 IG 截圖\"], \"blocking\": \"none\"}";
const PASS: &str = "{\"passed\": true, \"gaps\": [], \"blocking\": \"none\"}";

/// The worker: writes the goal, does the step and ticks it, says it is done; told to go on, it ticks it again.
fn worker(r: &Request) -> Reply {
    let told = all_text(r, Role::User).matches("【繼續】").count();
    let n = results_in(r);
    match n {
        0 => Reply::calls(&[("n1", "work_notes", json!({ "notes": OPEN }))]),
        _ if n < 2 + told * 2 && n % 2 == 1 => {
            Reply::calls(&[(&format!("a{n}"), "act", json!({ "n": n }))])
        }
        _ if n < 2 + told * 2 => {
            Reply::calls(&[(&format!("t{n}"), "work_notes", json!({ "notes": TICKED }))])
        }
        _ => Reply::text("改好了，截圖在上面。"),
    }
}

/// A Bot whose check answers `verdicts` in turn (the last one again after that).
async fn with_checks(name: &str, verdicts: &'static [&'static str]) -> (L, Arc<AtomicUsize>) {
    let seen = Arc::new(AtomicUsize::new(0));
    let count = seen.clone();
    let rule = move |r: &Request| {
        if is_verify(r) {
            let i = count.fetch_add(1, Ordering::SeqCst).min(verdicts.len() - 1);
            return Reply::text(verdicts[i]);
        }
        worker(r)
    };
    let l = lp(name, vec![notes_tool(), Probe::ok("act")], None, rule).await;
    l.say("c1", "/goal 簡介改好").await;
    (l, seen)
}

fn texts(v: &[Value]) -> Vec<String> {
    v.iter()
        .map(|h| h["text"].as_str().unwrap_or_default().to_owned())
        .collect()
}

#[tokio::test]
async fn a_failed_check_sends_its_gaps_back_and_a_pass_ends_the_turn() {
    let (l, seen) = with_checks("verify-loop", &[FAIL, PASS]).await;
    l.wait("turn.ended", 1).await;
    assert_eq!(l.ended().await["reason"], "done");
    assert_eq!(seen.load(Ordering::SeqCst), 2, "checked twice");
    let verdicts = l.bodies("goal.verdict").await;
    assert_eq!(verdicts.len(), 2, "{verdicts:?}");
    assert_eq!(verdicts[0]["passed"], false);
    assert_eq!(verdicts[0]["gaps"][0], "沒有 IG 截圖");
    assert_eq!(
        (verdicts[1]["passed"].clone(), verdicts[1]["round"].clone()),
        (json!(true), json!(2))
    );
    let hints = texts(&l.bodies("loop.hint").await);
    assert!(
        hints
            .iter()
            .any(|h| h.contains("驗收還沒過的地方：沒有 IG 截圖")),
        "{hints:?}"
    );
    let notes = texts(&l.bodies("work.notes").await);
    // the goal was opened again after the failure, and marked once it passed
    assert!(
        notes.iter().any(|n| n.starts_with("- [ ] 目標：簡介改好")),
        "{notes:?}"
    );
    assert!(
        notes
            .last()
            .unwrap()
            .starts_with("- [x] 目標：簡介改好（已驗收）"),
        "{notes:?}"
    );
}

#[tokio::test]
async fn the_check_is_given_the_goal_its_criteria_and_the_record_but_not_the_chat() {
    let (l, _) = with_checks("verify-input", &[PASS]).await;
    l.wait("turn.ended", 1).await;
    let asked: Vec<Request> = l.gw.requests().into_iter().filter(is_verify).collect();
    let input = all_text(&asked[0], Role::User);
    assert!(
        input.contains("目標：簡介改好") && input.contains("- IG 截圖是新簡介"),
        "{input}"
    );
    assert!(
        input.contains("→ act") && input.contains("改好了，截圖在上面。"),
        "{input}"
    );
    assert_eq!(asked[0].messages.len(), 2, "only its prompt and the input");
    assert!(asked[0].tools.is_empty(), "the Bot has no tool that looks");
}

#[tokio::test]
async fn a_check_that_keeps_failing_asks_the_person() {
    let (l, seen) = with_checks("verify-cap", &[FAIL]).await;
    l.wait("loop.paused", 1).await;
    assert_eq!(
        seen.load(Ordering::SeqCst),
        super::goal_end::MAX_CHECKS as usize
    );
    let paused = l.bodies("loop.paused").await;
    assert!(
        paused[0]["reason"]
            .as_str()
            .unwrap()
            .contains("stuck_goal_verify"),
        "{paused:?}"
    );
}

#[tokio::test]
async fn a_check_blocked_by_what_only_the_person_can_do_asks_them() {
    let person = "{\"passed\": false, \"gaps\": [\"要登入 IG\"], \"blocking\": \"needs_person\"}";
    let verdicts: &'static [&'static str] = Box::leak(Box::new([person]));
    let (l, _) = with_checks("verify-person", verdicts).await;
    l.wait("loop.paused", 1).await;
    let paused = l.bodies("loop.paused").await;
    assert!(
        paused[0]["reason"]
            .as_str()
            .unwrap()
            .contains("stuck_goal_person")
    );
    assert_eq!(l.bodies("goal.verdict").await[0]["needs_person"], true);
}

#[tokio::test]
async fn two_failures_with_different_gaps_make_it_change_its_method() {
    let other = "{\"passed\": false, \"gaps\": [\"FB 也沒改\"], \"blocking\": \"none\"}";
    let verdicts: &'static [&'static str] = Box::leak(Box::new([FAIL, other, PASS]));
    let (l, _) = with_checks("verify-change", verdicts).await;
    l.wait("turn.ended", 1).await;
    let hints = texts(&l.bodies("loop.hint").await);
    let changed: Vec<_> = hints
        .iter()
        .filter(|h| h.starts_with("【換方法】"))
        .collect();
    assert_eq!(changed.len(), 1, "{hints:?}");
    assert!(changed[0].contains("FB 也沒改"));
}

// the check may look (read_file runs) but not act (edit_file is refused); its looks are not the worker's steps
#[tokio::test]
async fn the_check_only_looks() {
    let checks = Arc::new(AtomicUsize::new(0));
    let count = checks.clone();
    let rule = move |r: &Request| {
        if !is_verify(r) {
            return worker(r);
        }
        match count.fetch_add(1, Ordering::SeqCst) {
            0 => Reply::calls(&[
                ("v1", "read_file", json!({ "path": "bio.txt" })),
                ("v2", "edit_file", json!({ "path": "bio.txt" })),
            ]),
            _ => Reply::text(PASS),
        }
    };
    let (read, edit) = (Probe::ok("read_file"), Probe::ok("edit_file"));
    let tools: Vec<Arc<dyn anybot_tools::Tool>> =
        vec![notes_tool(), Probe::ok("act"), read.clone(), edit.clone()];
    let l = lp("verify-looks", tools, None, rule).await;
    l.say("c1", "/goal 簡介改好").await;
    l.wait("turn.ended", 1).await;
    assert_eq!((read.count(), edit.count()), (1, 0));
    let asked: Vec<Request> = l.gw.requests().into_iter().filter(is_verify).collect();
    let offered: Vec<&str> = asked[0].tools.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(offered, ["read_file"], "only tools that look are offered");
    let finished = l.bodies("tool.finished").await;
    assert!(
        finished.iter().all(|f| f["name"] != "read_file"),
        "the check's looks are quiet"
    );
    assert_eq!(l.bodies("goal.verdict").await[0]["passed"], true);
}

// /check: the same check runs at the end, against the request before it
#[tokio::test]
async fn a_check_turn_ends_with_the_check_against_the_earlier_request() {
    let rule = |r: &Request| {
        if is_verify(r) {
            return Reply::text(PASS);
        }
        Reply::text("首頁標題是 Hi，對了。")
    };
    let l = lp("verify-slash-check", Vec::new(), None, rule).await;
    l.say("c1", "把首頁標題改成 Hi").await;
    l.wait("turn.ended", 1).await;
    assert!(
        l.bodies("goal.verdict").await.is_empty(),
        "a plain turn has no check"
    );
    l.say("c2", "/check").await;
    l.wait("turn.ended", 2).await;
    let verdicts = l.bodies("goal.verdict").await;
    assert_eq!(
        (verdicts[0]["scope"].clone(), verdicts[0]["passed"].clone()),
        (json!("check"), json!(true))
    );
    let asked: Vec<Request> = l.gw.requests().into_iter().filter(is_verify).collect();
    assert!(all_text(&asked[0], Role::User).contains("原本的要求：把首頁標題改成 Hi"));
}
