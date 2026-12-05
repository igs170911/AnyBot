//! Tests of the workflow tool against a database and the engine.

use std::sync::Arc;

use anybot_tools::Tool;
use anybot_tools::test_support::{Setup, setup};
use serde_json::{Value, json};

use super::WorkflowTool;
use crate::Flows;
use crate::test_support::{Fake, settled};

async fn call(tool: &WorkflowTool, s: &Setup, args: Value) -> anybot_tools::ToolOutput {
    let (ctx, _stop) = s.ctx("c1");
    tool.run(args, ctx).await
}

fn bound(s: &Setup) -> (WorkflowTool, Fake) {
    let tool = WorkflowTool::default();
    let fake = Fake::default();
    tool.bind(Flows::new(s.db.clone(), Arc::new(fake.clone())));
    (tool, fake)
}

async fn changed(s: &Setup) -> Vec<(anybot_store::NewEvent, Value)> {
    let evs = s.db.read_since(0, 500).await.unwrap();
    evs.into_iter()
        .filter(|e| e.data.kind == "flow.changed")
        .map(|e| {
            let b = serde_json::from_str(&e.data.body).unwrap();
            (e.data, b)
        })
        .collect()
}

// FR-wf-21, FR-wf-22, FR-wf-24: made, changed with a version kept first, lit cards named
#[tokio::test]
async fn made_listed_shown_changed_and_deleted() {
    let s = setup("wf-tool-crud", 1).await;
    let (tool, _) = bound(&s);
    let out = call(&tool, &s, json!({ "action": "list" })).await;
    assert_eq!(out.text, "還沒有工作流。");
    let out = call(&tool, &s, json!({ "action": "create", "name": "晨報",
        "steps": [{ "kind": "bot", "task": "找新聞" }], "notes": [{ "text": "早一點？", "near": 2 }] })).await;
    assert!(!out.is_error, "{}", out.text);
    assert!(out.text.starts_with("已建立工作流 #"), "{}", out.text);
    let id = out.detail.as_ref().unwrap()["flow_id"].as_i64().unwrap();
    assert_eq!(out.detail.unwrap()["scheduled"], json!(false));
    let ev = changed(&s).await;
    assert_eq!(
        (ev[0].0.bot_id, ev[0].0.thread_id),
        (Some(s.bot), Some(s.thread))
    );
    assert_eq!(ev[0].1["touched"], json!([1, 2, 3]));
    let g: crate::Graph =
        serde_json::from_str(&s.db.get_flow(id).await.unwrap().unwrap().graph).unwrap();
    assert_eq!(g.notes[0].author, "測試");

    let out = call(&tool, &s, json!({ "action": "edit", "steps": [{ "kind": "output", "notify": true }], "name": "晚報" })).await;
    assert!(
        out.text.contains("新增 #4；名稱改成「晚報」"),
        "{}",
        out.text
    );
    let vs = s.db.flow_versions(id).await.unwrap();
    assert_eq!(
        (vs[0].reason.as_str(), vs[0].name.as_str()),
        ("bot", "晨報")
    );
    assert_eq!(changed(&s).await[1].1["touched"], json!([4]));

    let out = call(&tool, &s, json!({ "action": "list" })).await;
    assert_eq!(out.text, format!("#{id}「晚報」 2 個步驟 · 手動"));
    let out = call(&tool, &s, json!({ "action": "show", "id": id })).await;
    assert!(
        out.text.contains("#2 Bot 做事（測試）：找新聞 → #4"),
        "{}",
        out.text
    );
    assert!(call(&tool, &s, json!({ "action": "edit" })).await.is_error);
    assert!(
        call(&tool, &s, json!({ "action": "show", "id": 99 }))
            .await
            .text
            .contains("#99")
    );

    let out = call(&tool, &s, json!({ "action": "delete" })).await;
    assert!(out.is_error && out.text.contains("id"));
    let out = call(&tool, &s, json!({ "action": "delete", "id": id })).await;
    assert_eq!(out.text, "已刪除工作流「晚報」（使用者可以在畫面上復原）。");
    assert!(s.db.get_flow(id).await.unwrap().is_none());
    assert!(
        call(&tool, &s, json!({ "action": "fly" }))
            .await
            .text
            .contains("不認得")
    );
}

// FR-wf-21: run and stop go through the engine, as the Bot
#[tokio::test]
async fn run_and_stop_go_through_the_engine() {
    let s = setup("wf-tool-run", 1).await;
    let (tool, fake) = bound(&s);
    call(&tool, &s, json!({ "action": "create", "name": "空的" })).await;
    let out = call(&tool, &s, json!({ "action": "run" })).await;
    assert!(
        out.is_error && out.text.contains("還沒有連任何步驟"),
        "{}",
        out.text
    );
    assert!(
        call(&tool, &s, json!({ "action": "stop" }))
            .await
            .text
            .contains("沒有在跑")
    );
    call(
        &tool,
        &s,
        json!({ "action": "edit", "steps": [{ "task": "做事" }] }),
    )
    .await;
    fake.with(|x| x.held.push(s.bot));
    let out = call(&tool, &s, json!({ "action": "run" })).await;
    assert_eq!(out.text, "已開始執行「空的」。");
    fake.open(1).await;
    assert!(
        call(&tool, &s, json!({ "action": "run" }))
            .await
            .text
            .contains("已經在跑了")
    );
    let runs = s.db.unfinished_flow_runs().await.unwrap();
    assert_eq!(runs[0].by, format!("bot:{}", s.bot));
    let out = call(&tool, &s, json!({ "action": "stop" })).await;
    assert_eq!(out.text, "已停止「空的」這次的執行。");
    fake.let_go();
    assert_eq!(settled(&s.db, runs[0].id).await.state, "stopped");
}

// FR-sch-19, FR-sch-3: a schedule made in the chat, and a time that never comes is refused
#[tokio::test]
async fn a_schedule_is_made_and_a_bad_time_is_refused() {
    let s = setup("wf-tool-sched", 1).await;
    let (tool, _) = bound(&s);
    let out = call(
        &tool,
        &s,
        json!({ "action": "create", "name": "晨報",
        "schedule": { "freq": "days", "time": "08:00" }, "steps": [{ "task": "整理新聞" }] }),
    )
    .await;
    assert!(!out.is_error, "{}", out.text);
    assert_eq!(out.detail.unwrap()["scheduled"], json!(true));
    assert!(
        out.text.contains("#1 觸發：定時 每天 08:00 → #2"),
        "{}",
        out.text
    );
    let out = call(
        &tool,
        &s,
        json!({ "action": "edit", "schedule": { "freq": "days", "time": "25:00" } }),
    )
    .await;
    assert!(
        out.is_error && out.text.contains("排程有問題"),
        "{}",
        out.text
    );
    let out = call(&tool, &s, json!({ "action": "edit", "schedule": { "freq": "once", "date": "2001-01-01", "time": "08:00" } })).await;
    assert!(
        out.is_error && out.text.contains("不會再到"),
        "{}",
        out.text
    );
    let out = call(&tool, &s, json!({ "action": "edit", "manual_only": true })).await;
    assert_eq!(out.detail.unwrap()["scheduled"], json!(false));
}

#[tokio::test]
async fn without_the_engine_running_says_so() {
    let s = setup("wf-tool-unbound", 1).await;
    let tool = WorkflowTool::default();
    call(
        &tool,
        &s,
        json!({ "action": "create", "steps": [{ "task": "x" }] }),
    )
    .await;
    let out = call(&tool, &s, json!({ "action": "run" })).await;
    assert!(
        out.is_error && out.text.contains("還沒準備好"),
        "{}",
        out.text
    );
}
