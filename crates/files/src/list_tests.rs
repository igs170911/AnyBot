//! Tests of `list_dir`: ordering, sizes, hidden entries, limits and errors.

use std::path::Path;
use std::sync::Arc;

use serde_json::json;

use super::{MAX_ENTRIES, size};
use crate::tests::rig::{Rig, rig};
use crate::{Hide, words};

struct HideNamed(&'static str);

impl Hide for HideNamed {
    fn hidden(&self, _: i64, path: &Path) -> bool {
        path.file_name().is_some_and(|n| n == self.0)
    }
}

async fn list(r: &Rig, args: serde_json::Value) -> (bool, String) {
    let o = r.call("list_dir", args).await;
    (o.is_error, o.text)
}

#[test]
fn sizes_are_shown_in_bytes_kilobytes_or_megabytes() {
    assert_eq!(size(0), "0 B");
    assert_eq!(size(1023), "1023 B");
    assert_eq!(size(1024), "1.0 KB");
    assert_eq!(size(1536), "1.5 KB");
    assert_eq!(size(1_048_575), "1024.0 KB");
    assert_eq!(size(1_048_576), "1.0 MB");
    assert_eq!(size(5 * 1_048_576 + 524_288), "5.5 MB");
}

#[tokio::test]
async fn folders_come_first_then_files_with_sizes_each_sorted() {
    let r = rig("list-order").await;
    r.write("b.txt", "12345");
    r.write("a.txt", "");
    r.write("zdir/x", "x");
    r.write("adir/x", "x");
    let (err, text) = list(&r, json!({})).await;
    assert!(!err, "{text}");
    assert_eq!(text, "adir/\nzdir/\na.txt  (0 B)\nb.txt  (5 B)");
}

#[tokio::test]
async fn a_sub_folder_is_listed_by_its_relative_path() {
    let r = rig("list-sub").await;
    r.write("src/main.rs", "fn main() {}");
    let (err, text) = list(&r, json!({"path": "src"})).await;
    assert!(!err);
    assert_eq!(text, "main.rs  (12 B)");
}

#[tokio::test]
async fn an_empty_folder_says_so() {
    let r = rig("list-empty").await;
    std::fs::create_dir_all(r.path("void")).unwrap();
    assert_eq!(
        list(&r, json!({"path": "void"})).await,
        (false, words::EMPTY_DIR.into())
    );
}

#[tokio::test]
async fn a_file_is_not_a_folder() {
    let r = rig("list-file").await;
    r.write("a.txt", "x");
    let (err, text) = list(&r, json!({"path": "a.txt"})).await;
    assert!(err);
    assert_eq!(text, words::not_dir("a.txt"));
}

#[tokio::test]
async fn a_missing_folder_suggests_what_is_alike() {
    let r = rig("list-missing").await;
    std::fs::create_dir_all(r.path("documents")).unwrap();
    let (err, text) = list(&r, json!({"path": "document"})).await;
    assert!(err);
    assert!(
        text.contains("找不到 document") && text.contains("documents"),
        "{text}"
    );
}

#[tokio::test]
async fn the_data_folder_of_anybot_is_not_listed() {
    let r = rig("list-private").await;
    let data = r.db.path().parent().unwrap().to_path_buf();
    let (err, text) = list(&r, json!({"path": data.to_str().unwrap()})).await;
    assert!(err);
    assert_eq!(text, words::SAFE_HOME);
}

#[tokio::test]
async fn a_link_to_a_folder_counts_as_a_folder_and_a_broken_link_is_a_bare_name() {
    let r = rig("list-links").await;
    std::fs::create_dir_all(r.path("real")).unwrap();
    std::os::unix::fs::symlink(r.path("real"), r.path("alias")).unwrap();
    std::os::unix::fs::symlink(r.path("nowhere"), r.path("dangling")).unwrap();
    let (_, text) = list(&r, json!({})).await;
    assert_eq!(text, "alias/\nreal/\ndangling");
}

#[tokio::test]
async fn hidden_entries_are_left_out() {
    let r = rig("list-hidden").await;
    r.write("secret.key", "k");
    r.write("open.txt", "o");
    let files = r.files.clone().with_hide(Arc::new(HideNamed("secret.key")));
    let tool = files
        .tools()
        .into_iter()
        .find(|t| t.name() == "list_dir")
        .unwrap();
    let o = tool.run(json!({}), r.ctx()).await;
    assert_eq!(o.text, "open.txt  (1 B)");
}

#[tokio::test]
async fn a_very_long_listing_is_cut_with_a_count_of_what_is_left() {
    let r = rig("list-long").await;
    for i in 0..MAX_ENTRIES + 7 {
        std::fs::write(r.path(&format!("f{i:05}")), "").unwrap();
    }
    let (err, text) = list(&r, json!({})).await;
    assert!(!err);
    // the listing itself is long, so the model gets its head and tail; the note is in the tail
    assert!(
        text.contains(&words::cut_more(7)),
        "{}",
        &text[text.len() - 60..]
    );
    assert!(text.contains("read_result") && text.contains("f00000"));
}
