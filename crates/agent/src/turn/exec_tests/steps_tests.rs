//! 步驟紀錄的測試：每個呼叫說自己是看或做、看的是不是剛做的結果、有沒有進展。

use super::*;

// INV-step-2
#[tokio::test]
async fn every_call_says_whether_it_only_looks_or_acts() {
    let look = Probe::new("read_file", |_| ToolOutput::ok("x"));
    let act = Probe::new("act", |_| ToolOutput::ok("做好了"));
    let l = lp("exec-step", vec![look.clone(), act.clone()], None, {
        let first = std::sync::Mutex::new(Some(Reply::calls(&[
            ("c1", "read_file", json!({ "path": "a.txt" })),
            ("c2", "act", json!({})),
        ])));
        move |r: &Request| {
            if results_in(r) == 0 {
                first
                    .lock()
                    .unwrap()
                    .take()
                    .unwrap_or_else(|| Reply::text("好"))
            } else {
                Reply::text("好")
            }
        }
    })
    .await;
    l.say("c1", "做").await;
    l.wait("turn.ended", 1).await;
    let calls = l.bodies("tool.call").await;
    let c1 = finished(&calls, "c1");
    let c2 = finished(&calls, "c2");
    assert_eq!(
        (c1["step"]["id"].as_str(), c1["step"]["kind"].as_str()),
        (Some("c1"), Some("observe"))
    );
    assert_eq!(
        (c2["step"]["id"].as_str(), c2["step"]["kind"].as_str()),
        (Some("c2"), Some("act"))
    );
}

// INV-step-3
#[tokio::test]
async fn a_read_of_what_an_act_changed_is_a_verify_that_points_at_the_act() {
    let (edit, read) = (Probe::ok("edit_file"), Probe::ok("read_file"));
    let rule = |r: &Request| match results_in(r) {
        0 => Reply::calls(&[("c1", "edit_file", json!({ "path": "a.txt" }))]),
        1 => Reply::calls(&[("c2", "read_file", json!({ "path": "a.txt" }))]),
        _ => Reply::text("好"),
    };
    let tools: Vec<Arc<dyn anybot_tools::Tool>> = vec![edit.clone(), read.clone()];
    let l = lp("exec-verify", tools, None, rule).await;
    l.say("c1", "做").await;
    l.wait("turn.ended", 1).await;
    let calls = l.bodies("tool.call").await;
    let act_end = l
        .events()
        .await
        .into_iter()
        .find(|e| {
            e.data.kind == "tool.finished"
                && serde_json::from_str::<Value>(&e.data.body).unwrap()["id"] == "c1"
        })
        .map(|e| e.seq)
        .unwrap();
    let second = finished(&calls, "c2");
    assert_eq!(second["step"]["kind"], "verify");
    assert_eq!(second["step"]["depends_on"], json!(["c1"]));
    assert_eq!(
        second["step"]["evidence_refs"],
        json!([format!("event:{act_end}")])
    );
    assert_eq!(finished(&calls, "c1")["step"]["kind"], "act");
}

// INV-prog-1
#[tokio::test]
async fn a_look_that_says_what_an_earlier_one_said_makes_no_progress() {
    let reads = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let n = reads.clone();
    let read = Probe::new("read_file", move |_| {
        match n.fetch_add(1, std::sync::atomic::Ordering::Relaxed) {
            0 => ToolOutput::ok("價格 100 更新 12:00:01"),
            1 => ToolOutput::ok("價格 100 更新 12:00:09"),
            _ => ToolOutput::ok("價格 101"),
        }
    });
    let rule = |r: &Request| match results_in(r) {
        0 => Reply::calls(&[("c1", "read_file", json!({ "path": "a.txt", "limit": 1 }))]),
        1 => Reply::calls(&[("c2", "read_file", json!({ "path": "a.txt", "limit": 2 }))]),
        2 => Reply::calls(&[("c3", "read_file", json!({ "path": "a.txt", "limit": 3 }))]),
        _ => Reply::text("好"),
    };
    let l = lp("exec-progress", vec![read.clone()], None, rule).await;
    l.say("c1", "做").await;
    l.wait("turn.ended", 1).await;
    let done = l.bodies("tool.finished").await;
    let progress = |id: &str| finished(&done, id)["progress"].clone();
    assert_eq!(
        (
            progress("c1")["class"].as_str(),
            progress("c1")["new"].as_bool()
        ),
        (Some("exploring"), Some(true))
    );
    assert_eq!(
        (
            progress("c2")["class"].as_str(),
            progress("c2")["new"].as_bool()
        ),
        (Some("no_progress"), Some(false))
    );
    assert_eq!(
        (
            progress("c3")["class"].as_str(),
            progress("c3")["new"].as_bool()
        ),
        (Some("exploring"), Some(true))
    );
}

// INV-tool-7
#[tokio::test]
async fn tool_defs_are_sorted_by_name_for_prefix_cache_stability() {
    let seen = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let capture = seen.clone();
    let tools: Vec<Arc<dyn anybot_tools::Tool>> = vec![
        Probe::new("zebra_tool", |_| ToolOutput::ok("ok")),
        Probe::new("alpha_tool", |_| ToolOutput::ok("ok")),
        Probe::new("mid_tool", |_| ToolOutput::ok("ok")),
    ];
    let rule = move |r: &Request| {
        if let Ok(mut g) = capture.lock() {
            *g = r.tools.iter().map(|t| t.name.clone()).collect();
        }
        Reply::text("done")
    };
    let l = lp("tool-order", tools, None, rule).await;
    l.say("c1", "hi").await;
    l.wait("turn.ended", 1).await;
    let names = seen.lock().unwrap().clone();
    let mut sorted = names.clone();
    sorted.sort();
    assert_eq!(names, sorted);
    assert!(names.contains(&"alpha_tool".to_owned()));
    assert!(names.contains(&"zebra_tool".to_owned()));
}

// INV-prog-2
#[tokio::test]
async fn repeated_no_progress_is_recorded_but_does_not_steer_the_loop_yet() {
    let reads = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let n = reads.clone();
    let read = Probe::new("read_file", move |_| {
        let i = n.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        ToolOutput::ok(format!("價格 100 更新 12:00:0{i}"))
    });
    let rule = |r: &Request| match results_in(r) {
        0 => Reply::calls(&[("c1", "read_file", json!({ "path": "a.txt", "limit": 1 }))]),
        1 => Reply::calls(&[("c2", "read_file", json!({ "path": "a.txt", "limit": 2 }))]),
        2 => Reply::calls(&[("c3", "read_file", json!({ "path": "a.txt", "limit": 3 }))]),
        3 => Reply::calls(&[("c4", "read_file", json!({ "path": "a.txt", "limit": 4 }))]),
        _ => Reply::text("完成"),
    };
    let l = lp("exec-no-progress-shadow", vec![read], None, rule).await;
    l.say("c1", "查").await;
    l.wait("turn.ended", 1).await;
    assert_eq!(l.ended().await["reason"], "done");
    assert!(l.bodies("loop.paused").await.is_empty());
}

// INV-err-1
#[tokio::test]
async fn tool_finished_records_structured_error_kind_and_guides_recovery() {
    let probe = Probe::new("read_file", |args| {
        match args["path"].as_str().unwrap_or("") {
            "ok.txt" => ToolOutput::ok("hello"),
            "explicit.txt" => {
                ToolOutput::error_with_kind(anybot_tools::ToolErrorKind::Transient, "busy")
            }
            other => ToolOutput::error(format!("No such file or directory: {other}")),
        }
    });
    let rule = |r: &Request| match results_in(r) {
        0 => Reply::calls(&[("c0", "read_file", json!({ "path": "ok.txt" }))]),
        1 => Reply::calls(&[("c1", "read_file", json!({ "path": "explicit.txt" }))]),
        2 => Reply::calls(&[("c2", "read_file", json!({ "path": "m1.txt" }))]),
        3 => Reply::calls(&[("c3", "read_file", json!({ "path": "m2.txt" }))]),
        4 => Reply::calls(&[("c4", "read_file", json!({ "path": "m3.txt" }))]),
        _ => Reply::text("已收斂"),
    };
    let l = lp("exec-error-kind", vec![probe], None, rule).await;
    l.say("c1", "讀檔").await;
    l.wait("turn.ended", 1).await;
    let finished = l.bodies("tool.finished").await;
    let by_id = |id: &str| finished.iter().find(|b| b["id"] == id).unwrap();
    assert!(by_id("c0").get("error_kind").is_none());
    assert_eq!(by_id("c1")["error_kind"], "transient");
    assert_eq!(by_id("c2")["error_kind"], "not_found");
    assert_eq!(by_id("c4")["error_kind"], "not_found");
    let hints = l.bodies("loop.hint").await;
    assert!(
        hints
            .iter()
            .any(|h| h["text"].as_str().is_some_and(|t| t.contains("目標不存在"))),
        "expected structured NotFound recovery hint in loop.hint: {hints:?}"
    );
}
