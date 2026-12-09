//! Tests of planning (/plan): only calls that look run until the person approves, and the approval
//! turns the plan's goal into the goal of the next turn.

use std::sync::Arc;

use anybot_provider::{Request, Role};
use serde_json::json;

use crate::test_support::lp::lp;
use crate::test_support::scripted::{Probe, Reply, all_text, results_in};

fn notes_tool() -> Arc<dyn anybot_tools::Tool> {
    anybot_tools::builtin_tools()
        .into_iter()
        .find(|t| t.name() == "work_notes")
        .unwrap()
}

const PLAN: &str = "- [ ] 計畫目標：官網改版\n- [ ] 驗收：首頁有新標題\n- [ ] 改首頁標題";

// a plan looks (read_file runs), cannot act (edit_file is refused) and ends with its open steps waiting
#[tokio::test]
async fn while_planning_a_call_that_acts_is_refused_and_one_that_looks_runs() {
    let rule = |r: &Request| match results_in(r) {
        0 => Reply::calls(&[
            ("r1", "read_file", json!({ "path": "index.html" })),
            ("e1", "edit_file", json!({ "path": "index.html" })),
        ]),
        1 | 2 => Reply::calls(&[("n1", "work_notes", json!({ "notes": PLAN }))]),
        _ => Reply::text("計畫如上，照做嗎？"),
    };
    let (read, edit) = (Probe::ok("read_file"), Probe::ok("edit_file"));
    let tools: Vec<Arc<dyn anybot_tools::Tool>> = vec![read.clone(), edit.clone(), notes_tool()];
    let l = lp("plan-refuse", tools, None, rule).await;
    l.say("c1", "/plan 官網改版").await;
    l.wait("turn.ended", 1).await;
    assert_eq!(read.count(), 1, "looking runs");
    assert_eq!(edit.count(), 0, "acting is refused");
    let refused: Vec<_> = l
        .bodies("tool.finished")
        .await
        .into_iter()
        .filter(|b| b["name"] == "edit_file")
        .collect();
    assert_eq!(refused[0]["outcome"], "denied");
    assert!(refused[0]["text"].as_str().unwrap().contains("/plan"));
    assert_eq!(l.ended().await["reason"], "done");
    // the open steps of the plan do not send it on: the plan waits for the person
    assert!(l.bodies("loop.hint").await.is_empty());
}

// 「照這個計畫做」: the plan's goal becomes the goal, the model is told so, and acting runs again
#[tokio::test]
async fn approving_the_plan_ends_planning_and_turns_its_goal_into_the_goal() {
    let rule = |r: &Request| {
        let approved = all_text(r, Role::User).contains("【計畫核准】");
        match (approved, results_in(r)) {
            (false, 0) => Reply::calls(&[("n1", "work_notes", json!({ "notes": PLAN }))]),
            (false, _) => Reply::text("計畫如上。"),
            (true, 0 | 1) => Reply::calls(&[("e1", "edit_file", json!({ "path": "x" }))]),
            (true, 2) => Reply::calls(&[(
                "n2",
                "work_notes",
                json!({ "notes": "- [x] 目標：官網改版\n- [x] 改首頁標題" }),
            )]),
            (true, _) => Reply::text("改好了。"),
        }
    };
    let edit = Probe::ok("edit_file");
    let tools: Vec<Arc<dyn anybot_tools::Tool>> = vec![edit.clone(), notes_tool()];
    let l = lp("plan-approve", tools, None, rule).await;
    l.say("c1", "/plan 官網改版").await;
    l.wait("turn.ended", 1).await;
    l.say("c2", "照這個計畫做").await;
    l.wait("turn.ended", 2).await;
    assert!(edit.count() >= 1, "acting runs after the approval");
    let notes = l.bodies("work.notes").await;
    assert!(
        notes.iter().any(|n| n["text"]
            .as_str()
            .unwrap()
            .starts_with("- [ ] 目標：官網改版")),
        "{notes:?}"
    );
    let hints = l.bodies("loop.hint").await;
    assert!(hints[0]["text"].as_str().unwrap().contains("【計畫核准】"));
}
