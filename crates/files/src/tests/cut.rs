//! Cut output can be read on (#291): read_file stops at a whole line and says
//! the offset; long command output says which id and offset read the middle.

use serde_json::json;

use super::rig::rig;

fn after<'a>(text: &'a str, key: &str) -> &'a str {
    let at = text.find(key).unwrap() + key.len();
    let rest = &text[at..];
    let end = rest
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(rest.len());
    &rest[..end]
}

#[tokio::test]
async fn read_file_stops_at_a_whole_line_and_reading_on_continues_there() {
    let r = rig("cut-read").await;
    let text: String = (1..=3000)
        .map(|n| format!("row {n:05} {}\n", "y".repeat(40)))
        .collect();
    r.write("big.txt", &text);
    let o = r.call("read_file", json!({"path": "big.txt"})).await;
    assert!(!o.is_error);
    assert!(
        o.text.chars().count() <= anybot_tools::MAX_RESULT_CHARS,
        "{}",
        o.text.len()
    );
    assert!(
        o.text.contains("共 3000 行"),
        "{}",
        &o.text[o.text.len() - 200..]
    );
    let next: usize = after(&o.text, "offset=").parse().unwrap();
    let last_shown = o.text.lines().rev().nth(1).unwrap();
    assert!(
        last_shown.contains(&format!("row {:05}", next - 1)),
        "{last_shown}"
    );
    let o = r
        .call("read_file", json!({"path": "big.txt", "offset": next}))
        .await;
    assert!(
        o.text.starts_with(&format!("{next:>6}\trow {next:05}")),
        "{}",
        &o.text[..40]
    );
}

// FR-files-9
#[tokio::test]
async fn long_command_output_says_how_to_read_the_middle() {
    let r = rig("cut-shell").await;
    let o = r.call("shell", json!({"command": "seq 1 20000"})).await;
    assert!(!o.is_error);
    assert!(o.text.contains("read_result"), "no pointer");
    let id: u64 = after(&o.text, "id=").parse().unwrap();
    let offset: u64 = after(&o.text, "offset=").parse().unwrap();
    let head_end = o.text.find("\n…（").unwrap();
    let head = &o.text[..head_end];
    let rest = r
        .call("read_result", json!({"id": id, "offset": offset}))
        .await;
    assert!(!rest.is_error, "{}", rest.text);
    // the stored text goes on right where the head stopped
    let whole: String = (1..=20000).map(|n| format!("{n}\n")).collect();
    assert!(whole.starts_with(head));
    assert!(
        whole[head.len()..].starts_with(&rest.text[..50]),
        "{}",
        &rest.text[..50]
    );
}

// FR-act-3
#[tokio::test]
async fn the_same_long_output_is_kept_once_as_a_blob() {
    let r = rig("cut-blob").await;
    let a = r.call("shell", json!({"command": "seq 1 20000"})).await;
    let b = r.call("shell", json!({"command": "seq 1 20000"})).await;
    let (ia, ib): (u64, u64) = (
        after(&a.text, "id=").parse().unwrap(),
        after(&b.text, "id=").parse().unwrap(),
    );
    assert_eq!(ia, ib, "same content, same id");
    let blobs = anybot_tools::paths::data_dir(&r.db).join(anybot_store::BLOB_DIR);
    let kept: usize = std::fs::read_dir(&blobs)
        .unwrap()
        .flatten()
        .map(|d| std::fs::read_dir(d.path()).unwrap().count())
        .sum();
    assert_eq!(kept, 1);
}

#[tokio::test]
async fn outputs_kept_before_blobs_still_read_back() {
    let r = rig("cut-legacy").await;
    let dir = anybot_tools::paths::data_dir(&r.db).join("tool-output");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("1000000005.txt"), "old output").unwrap();
    let o = r.call("read_result", json!({"id": 1_000_000_005u64})).await;
    assert_eq!(o.text, "old output");
    let gone = r
        .call("read_result", json!({"id": 10_000_000_000_001u64}))
        .await;
    assert!(gone.is_error, "{}", gone.text);
    assert!(gone.text.contains("過期"), "{}", gone.text);
}

async fn say(r: &super::rig::Rig, thread: i64, kind: &str, body: serde_json::Value) -> u64 {
    let mut e = anybot_store::NewEvent::new(kind, "bot", body.to_string());
    e.thread_id = Some(thread);
    e.bot_id = Some(r.bot);
    r.db.append(e).await.unwrap()
}

#[tokio::test]
// INV-ctx-3
async fn an_answer_shrunk_in_the_history_reads_back_whole_by_its_seq() {
    let r = rig("cut-answer").await;
    let done = say(
        &r,
        r.thread,
        "text.done",
        json!({"text": "全部", "final": "最後的話 ```widget\n<x/>\n```"}),
    )
    .await;
    let step = say(
        &r,
        r.thread,
        "step.model",
        json!({"text": "中途的話", "calls": []}),
    )
    .await;
    let o = r.call("read_result", json!({"id": done})).await;
    assert_eq!(o.text, "最後的話 ```widget\n<x/>\n```");
    let o = r.call("read_result", json!({"id": step})).await;
    assert_eq!(o.text, "中途的話");
}

#[tokio::test]
async fn another_threads_answer_cannot_be_read() {
    let r = rig("cut-other-thread").await;
    let other = r.db.create_thread(r.bot).await.unwrap().unwrap().id;
    let seq = say(&r, other, "text.done", json!({"text": "別人的秘密"})).await;
    let o = r.call("read_result", json!({"id": seq})).await;
    assert!(!o.text.contains("別人的秘密"), "{}", o.text);
}
