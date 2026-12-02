//! Tests of `send_file`: what is put into the chat, size limits and refusals.

use serde_json::{Value, json};

use super::{DEFAULT_MAX_MB, human, max_bytes, too_big};
use crate::tests::rig::{Rig, rig};
use crate::words;

async fn send(r: &Rig, args: Value) -> anybot_tools::ToolOutput {
    r.call("send_file", args).await
}

#[test]
fn sizes_are_shown_in_bytes_kilobytes_or_megabytes() {
    assert_eq!(human(0), "0 B");
    assert_eq!(human(1023), "1023 B");
    assert_eq!(human(1024), "1.0 KB");
    assert_eq!(human(1_572_864), "1.5 MB");
}

#[test]
fn the_limit_message_rounds_the_size_up() {
    assert_eq!(too_big(1_048_577, 1_048_576), words::file_too_big(2, 1));
    assert_eq!(
        too_big(5 * 1_048_576, 2 * 1_048_576),
        words::file_too_big(5, 2)
    );
}

#[tokio::test]
async fn the_limit_is_fifty_megabytes_unless_the_setting_says_otherwise() {
    let r = rig("send-max").await;
    assert_eq!(max_bytes(&r.ctx()).await, DEFAULT_MAX_MB * 1024 * 1024);
    r.set("files.max_mb", json!(3)).await;
    assert_eq!(max_bytes(&r.ctx()).await, 3 * 1024 * 1024);
}

#[tokio::test]
async fn a_file_is_put_into_the_chat_with_its_details() {
    let r = rig("send-file").await;
    r.write("report.txt", "hello");
    let o = send(&r, json!({"path": "report.txt"})).await;
    assert!(!o.is_error, "{}", o.text);
    assert_eq!(o.text, words::sent("report.txt", "5 B"));
    let d = o.detail.unwrap();
    assert_eq!(d["kind"], "file");
    assert_eq!(d["file"]["name"], "report.txt");
    assert_eq!(d["file"]["bytes"], 5);
    assert!(
        r.path("report.txt").exists(),
        "a sent file stays where it was"
    );
}

#[tokio::test]
async fn a_folder_is_sent_as_a_zip_and_the_temporary_zip_is_removed() {
    let r = rig("send-dir").await;
    r.write("site/index.html", "<p>hi</p>");
    r.write("site/css/a.css", "p{}");
    let o = send(&r, json!({"path": "site"})).await;
    assert!(!o.is_error, "{}", o.text);
    let d = o.detail.unwrap();
    assert_eq!(d["file"]["name"], "site.zip");
    assert!(d["file"]["bytes"].as_i64().unwrap() > 0);
    let left: Vec<_> = std::fs::read_dir(r.db.files_folder())
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("tmp-zip"))
        .collect();
    assert!(left.is_empty());
}

#[tokio::test]
async fn a_file_over_the_limit_is_refused() {
    let r = rig("send-big").await;
    r.set("files.max_mb", json!(1)).await;
    r.write("a.txt", &"x".repeat(1_048_577));
    let o = send(&r, json!({"path": "a.txt"})).await;
    assert!(o.is_error);
    assert_eq!(o.text, words::file_too_big(2, 1));
}

#[tokio::test]
async fn a_folder_whose_files_add_up_over_the_limit_is_refused_before_zipping() {
    let r = rig("send-bigdir").await;
    r.set("files.max_mb", json!(1)).await;
    r.write("d/a.txt", &"x".repeat(700_000));
    r.write("d/b.txt", &"y".repeat(700_000));
    let o = send(&r, json!({"path": "d"})).await;
    assert!(o.is_error);
    assert_eq!(o.text, words::file_too_big(2, 1));
    let left = std::fs::read_dir(r.db.files_folder()).map_or(0, |d| d.flatten().count());
    assert_eq!(left, 0, "nothing was written");
}

#[tokio::test]
async fn another_machine_is_offline() {
    let r = rig("send-machine").await;
    r.write("a.txt", "x");
    let o = send(&r, json!({"path": "a.txt", "machine": "laptop"})).await;
    assert!(o.is_error);
    assert_eq!(o.text, words::machine_offline("laptop"));
    let host = send(&r, json!({"path": "a.txt", "machine": "host"})).await;
    assert!(!host.is_error);
}

#[tokio::test]
async fn the_path_is_required() {
    let r = rig("send-need").await;
    let o = send(&r, json!({})).await;
    assert!(
        o.is_error && o.text.starts_with(&words::need("path")),
        "{}",
        o.text
    );
}

#[tokio::test]
async fn a_missing_file_suggests_what_is_alike() {
    let r = rig("send-missing").await;
    r.write("report.txt", "x");
    let o = send(&r, json!({"path": "reprot.txt"})).await;
    assert!(o.is_error && o.text.contains("report.txt"), "{}", o.text);
}

#[tokio::test]
async fn anybots_own_data_is_never_sent() {
    let r = rig("send-private").await;
    let key = r.db.path().parent().unwrap().join("master.key");
    std::fs::write(&key, "k").unwrap();
    let o = send(&r, json!({"path": key.to_str().unwrap()})).await;
    assert_eq!((o.is_error, o.text.as_str()), (true, words::SAFE_HOME));
}
