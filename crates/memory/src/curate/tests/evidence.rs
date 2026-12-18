//! Integration tests for work-notes and high-signal tool evidence in memory curation (`INV-curate-2`).

use anybot_store::NewEvent;
use anybot_tools::NOTES_EVENT;
use serde_json::json;

use super::rig;

// INV-curate-2
#[tokio::test]
async fn curate_includes_latest_work_notes_and_high_signal_tool_evidence_without_noise() {
    let r = rig("evidence").await;
    // Seed an existing note so short user follow-ups can find it via work.notes fallback.
    r.chat("建立專案代號北極星，目標是第三季上線", "記下了")
        .await;
    r.model.says(&[
        r#"[{"op":"add","title":"專案代號北極星","content":"目標是第三季上線","kind":"project"}]"#,
    ]);
    assert_eq!(r.cur.curate_thread(r.s.thread).await.unwrap(), 1);

    let append = |kind: &str, body: serde_json::Value| {
        let mut e = NewEvent::new(kind, "bot", body.to_string());
        e.bot_id = Some(r.s.bot);
        e.thread_id = Some(r.s.thread);
        e
    };
    r.say("chat.user", "繼續").await;
    r.s.db
        .append(append(NOTES_EVENT, json!({ "text": "舊草稿" })))
        .await
        .unwrap();
    r.s.db
        .append(append(
            "tool.finished",
            json!({ "name": "read_file", "outcome": "done", "text": "NOISY_FILE_CONTENT" }),
        ))
        .await
        .unwrap();
    r.s.db
        .append(append(
            "tool.finished",
            json!({ "name": "shell", "outcome": "failed", "text": "環境缺少 ffmpeg" }),
        ))
        .await
        .unwrap();
    r.s.db
        .append(append(
            "tool.finished",
            json!({ "name": "ask_bot", "outcome": "done", "text": "設計確認主色改深藍" }),
        ))
        .await
        .unwrap();
    r.s.db
        .append(append(
            NOTES_EVENT,
            json!({ "text": "專案代號北極星：確定改用深藍主色" }),
        ))
        .await
        .unwrap();
    r.say("text.done", "已整理好").await;

    r.model.says(&["[]"]);
    assert_eq!(r.cur.curate_thread(r.s.thread).await.unwrap(), 0);
    let asked = r.model.asked.lock().unwrap();
    assert_eq!(asked.len(), 2);
    let prompt = &asked[1].1;
    assert!(
        prompt.contains("專案代號北極星：確定改用深藍主色"),
        "latest work.notes missing: {prompt}"
    );
    assert!(
        !prompt.contains("舊草稿"),
        "stale work.notes leaked: {prompt}"
    );
    assert!(
        !prompt.contains("NOISY_FILE_CONTENT"),
        "read_file dump leaked: {prompt}"
    );
    assert!(
        prompt.contains("環境缺少 ffmpeg"),
        "failed tool evidence missing: {prompt}"
    );
    assert!(
        prompt.contains("設計確認主色改深藍"),
        "ask_bot evidence missing: {prompt}"
    );
    assert!(
        prompt.contains("目標是第三季上線"),
        "short user prompt should retrieve related note via work.notes fallback: {prompt}"
    );
}
