//! A picture a tool took reaches the model with the result, and only the newest few stay (#555).

use std::sync::{Arc, Mutex};

use serde_json::json;

use crate::prompt::shots::{DROPPED, KEEP, PRUNE_AT};
use crate::test_support::build;
use crate::test_support::scripted::{Probe, Reply, Scripted, results_in};
use anybot_provider::Part;
use anybot_store::NewFile;
use anybot_tools::{ToolOutput, Toolbox};

fn pictures(parts: &[Part]) -> usize {
    parts
        .iter()
        .filter(|p| matches!(p, Part::Image { .. }))
        .count()
}

// FR-scr-1
#[tokio::test]
async fn each_screenshot_goes_to_the_model_and_only_the_newest_stay() {
    let id = Arc::new(Mutex::new(String::new()));
    let shown = id.clone();
    let look = Probe::new("look", move |_| {
        let id = shown.lock().unwrap().clone();
        ToolOutput::ok("畫面").with_detail(
            json!({"kind": "file", "file": {"id": id, "mime": "image/png", "name": "screen.png"}}),
        )
    });
    let rounds = PRUNE_AT;
    let gw = Scripted::new(move |r| {
        let n = results_in(r);
        if n < rounds {
            Reply::calls(&[(&format!("c{n}"), "look", json!({ "n": n }))])
        } else {
            Reply::text("好")
        }
    });
    let mut tb = Toolbox::empty().with_gate(Arc::new(anybot_tools::test_support::AllowAll));
    tb.register(look);
    let (db, agent, bot, thread) = build("loop-shots", 1, gw.clone(), tb).await;
    let src = db.files_folder().join("shot-src.png");
    std::fs::create_dir_all(src.parent().unwrap()).unwrap();
    std::fs::write(&src, [137, 80, 78, 71]).unwrap();
    let f = NewFile {
        name: "screen.png".into(),
        bot_id: bot,
        thread_id: Some(thread),
        machine: "host".into(),
    };
    *id.lock().unwrap() = db.import_temp_file(src, f, true).await.unwrap().id;
    agent
        .send(thread, "c1".into(), "看".into(), crate::SendMode::Queue)
        .await
        .unwrap();
    crate::test_support::wait_for(&db, thread, "turn.ended", 1).await;
    let steps = gw.steps();
    // after the first look the model sees the picture right behind the result
    let first = steps[1].messages.last().unwrap();
    assert!(matches!(first.content[0], Part::ToolResult { .. }));
    assert!(matches!(&first.content[1], Part::Image { data, .. } if data == &[137, 80, 78, 71]));
    // between KEEP and PRUNE_AT - 1, earlier tool messages stay an exact prefix (preserves prompt cache)
    let before_batch = &steps[KEEP + 1].messages;
    let next_before_batch = &steps[KEEP + 2].messages;
    assert_eq!(
        before_batch[..],
        next_before_batch[..before_batch.len()],
        "prompt prefix stays intact between batch screenshot prunes"
    );
    // at the end (once PRUNE_AT is reached) only the newest KEEP pictures stay; older ones become a line
    let all: Vec<Part> = steps
        .last()
        .unwrap()
        .messages
        .iter()
        .flat_map(|m| m.content.clone())
        .collect();
    assert_eq!(pictures(&all), KEEP);
    let lines = all
        .iter()
        .filter(|p| matches!(p, Part::Text(t) if t == DROPPED))
        .count();
    assert_eq!(lines, rounds - KEEP);
    // the log built again gives the model the same
    let history = db.thread_history(thread).await.unwrap();
    let files = agent.load_files(&history).await.unwrap();
    let rebuilt = crate::prompt::build_messages_with("", &history, &files, Default::default());
    let again: Vec<Part> = rebuilt.into_iter().flat_map(|m| m.content).collect();
    assert_eq!(pictures(&again), KEEP);
}
