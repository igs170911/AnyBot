//! send_file: copy once by hash, folders as zip, the size limit, the gate.

use anybot_store::FileFilter;
use serde_json::json;

use super::rig::rig;
use crate::{data_dir, words, zip};

fn blobs(r: &super::rig::Rig) -> usize {
    std::fs::read_dir(data_dir(&r.db).join("files")).map_or(0, Iterator::count)
}

// FR-out-2, FR-out-3
#[tokio::test]
async fn a_file_goes_into_the_chat_once_however_often() {
    let r = rig("send-once").await;
    r.write("report.txt", "the report");
    let o = r.call("send_file", json!({ "path": "report.txt" })).await;
    assert!(!o.is_error, "{}", o.text);
    assert_eq!(o.text, words::sent("report.txt", "10 B"));
    let file = &o.detail.unwrap()["file"];
    assert_eq!(file["name"], "report.txt");
    assert_eq!(file["sha256"].as_str().unwrap().len(), 64);
    let again = r.call("send_file", json!({ "path": "report.txt" })).await;
    assert!(!again.is_error);
    let rows = r.db.list_files(FileFilter::default(), 10).await.unwrap();
    assert_eq!(rows.len(), 2, "two cards");
    assert_eq!(rows[0].sha256, rows[1].sha256);
    assert_eq!(blobs(&r), 1, "one stored copy, no temporary files");
    assert_eq!(
        std::fs::read(r.db.file_path(&rows[0])).unwrap(),
        b"the report"
    );
    assert_eq!((rows[0].dir.as_str(), rows[0].bot_id), ("out", r.bot));
    assert_eq!(rows[0].thread_id, Some(r.thread));
}

// FR-out-2
#[tokio::test]
async fn a_folder_is_zipped_first() {
    let r = rig("send-zip").await;
    r.write("site/index.html", "<p>hi</p>");
    r.write("site/css/a.css", "p{}");
    let o = r.call("send_file", json!({ "path": "site" })).await;
    assert!(!o.is_error, "{}", o.text);
    let rows = r.db.list_files(FileFilter::default(), 10).await.unwrap();
    assert_eq!(rows[0].name, "site.zip");
    let entries = zip::read_stored(&r.db.file_path(&rows[0])).unwrap();
    let names: Vec<&str> = entries.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["site/css/a.css", "site/index.html"]);
    assert_eq!(entries[1].1, b"<p>hi</p>");
    assert_eq!(blobs(&r), 1, "the temporary zip is gone");
}

// FR-out-2
#[tokio::test]
async fn too_big_missing_private_and_other_machines_are_refused() {
    let r = rig("send-refuse").await;
    r.set("files.max_mb", json!(1)).await;
    std::fs::write(r.path("big.bin"), vec![1u8; 2 * 1024 * 1024]).unwrap();
    let o = r.call("send_file", json!({ "path": "big.bin" })).await;
    assert!(o.is_error);
    assert_eq!(o.text, words::file_too_big(2, 1));
    let o = r.call("send_file", json!({ "path": "nope.txt" })).await;
    assert!(
        o.text.starts_with(&words::missing("nope.txt")),
        "{}",
        o.text
    );
    let own = data_dir(&r.db).join("anybot.db");
    let o = r.call("send_file", json!({ "path": own })).await;
    assert_eq!(o.text, words::SAFE_HOME);
    r.write("a.txt", "x");
    let o = r
        .call("send_file", json!({ "path": "a.txt", "machine": "build" }))
        .await;
    assert_eq!(o.text, words::machine_offline("build"));
    assert!(
        r.db.list_files(FileFilter::default(), 10)
            .await
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn the_gate_sees_it_as_a_file_read() {
    let r = rig("send-gate").await;
    let tool = r
        .files
        .tools()
        .into_iter()
        .find(|t| t.name() == "send_file")
        .unwrap();
    assert_eq!(tool.category(), Some("files"));
    assert_eq!(tool.kind(), Some("send"));
}

// FR-act-17
#[tokio::test]
async fn activity_search_finds_only_its_own_tasks() {
    use anybot_store::NewEvent;
    let r = rig("activity").await;
    let say = |bot: i64, thread: i64, kind: &str, body: serde_json::Value| {
        let mut e = NewEvent::new(kind, "bot", body.to_string());
        e.bot_id = Some(bot);
        e.thread_id = Some(thread);
        e.turn_id = Some(1);
        e
    };
    let (mine, other) = (r.bot, r.bot + 100);
    for (bot, thread, text) in [(mine, 900, "fix the build"), (other, 901, "secret plan")] {
        r.db.append(say(bot, thread, "chat.user", json!({ "text": text })))
            .await
            .unwrap();
        r.db.append(say(bot, thread, "turn.started", json!({})))
            .await
            .unwrap();
        let call =
            json!({ "id": "1", "name": "shell", "kind": "run", "args": { "command": "make" } });
        r.db.append(say(bot, thread, "tool.call", call))
            .await
            .unwrap();
        let done = json!({ "id": "1", "outcome": "done", "text": "ok" });
        r.db.append(say(bot, thread, "tool.finished", done))
            .await
            .unwrap();
        r.db.append(say(bot, thread, "turn.ended", json!({ "reason": "done" })))
            .await
            .unwrap();
    }
    let tool = r
        .files
        .tools()
        .into_iter()
        .find(|t| t.name() == "activity_search")
        .unwrap();
    let o = tool.run(json!({}), r.ctx()).await;
    assert!(!o.is_error, "{}", o.text);
    assert!(o.text.contains("fix the build") && o.text.contains("run shell make (done)"));
    assert!(!o.text.contains("secret plan"));
    let none = tool.run(json!({ "query": "zzz" }), r.ctx()).await;
    assert_eq!(none.text, words::NO_ACTIVITY);
}

// FR-out-4
#[tokio::test]
async fn an_attachment_is_copied_into_the_inbox_and_read_back() {
    use anybot_store::Attachment;
    let r = rig("inbox").await;
    let a = Attachment {
        id: "cd34".into(),
        name: "notes.txt".into(),
        bytes: 5,
        mime: "application/octet-stream".into(),
        image: false,
    };
    r.db.add_attachment(a, b"hello".to_vec()).await.unwrap();
    let src = r.db.attachment_file("cd34").await.unwrap().unwrap();
    let at = crate::save_to_inbox(&r.db, (r.bot, None), &src, "notes.txt")
        .await
        .unwrap();
    assert_eq!(at, "inbox/notes.txt");
    let again = crate::save_to_inbox(&r.db, (r.bot, None), &src, "notes.txt")
        .await
        .unwrap();
    assert_eq!(again, "inbox/notes (2).txt", "never overwrites");
    let o = r.call("read_file", json!({ "path": at })).await;
    assert!(o.text.contains("hello"), "{}", o.text);
}

// INV-work-1
#[tokio::test]
async fn in_a_project_the_tools_work_there_and_attachments_stay_out_of_git() {
    let mut r = rig("project").await;
    let dir = r.path("code/app");
    r.write("code/app/a.rs", "fn main() {}");
    let named = dir.display().to_string();
    let t = r.db.create_project_thread(r.bot, named.clone()).await;
    r.thread = t.unwrap().unwrap().id;
    let o = r.call("read_file", json!({ "path": "a.rs" })).await;
    assert!(o.text.contains("fn main"), "{}", o.text);
    let o = r.call("shell", json!({ "command": "pwd" })).await;
    assert!(o.text.contains(&named), "{}", o.text);
    let src = r.path("code/note.txt");
    std::fs::write(&src, "hello").unwrap();
    let at = crate::save_to_inbox(&r.db, (r.bot, Some(r.thread)), &src, "note.txt");
    let at = at.await.unwrap();
    let o = r.call("read_file", json!({ "path": at })).await;
    assert!(o.text.contains("hello"), "{}", o.text);
    let ignored = std::fs::read_to_string(dir.join(".anybot/.gitignore")).unwrap();
    assert_eq!(ignored, "*\n");
    // a project that is gone is said, not made again empty
    std::fs::remove_dir_all(&dir).unwrap();
    let o = r.call("read_file", json!({ "path": "a.rs" })).await;
    assert!(o.is_error && o.text.contains(&named), "{}", o.text);
    assert!(!dir.exists());
}
