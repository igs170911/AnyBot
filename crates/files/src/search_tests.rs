//! Tests of `search`: what is found, how it is shown, the filters and the limits.

use std::path::Path;
use std::sync::Arc;

use serde_json::{Value, json};

use super::{MAX_LINE_CHARS, MAX_LINES, clip_line};
use crate::tests::rig::{Rig, rig};
use crate::{Hide, words};

struct HideNamed(&'static str);

impl Hide for HideNamed {
    fn hidden(&self, _: i64, path: &Path) -> bool {
        path.file_name().is_some_and(|n| n == self.0)
    }
}

async fn find(r: &Rig, args: Value) -> (bool, String) {
    let o = r.call("search", args).await;
    (o.is_error, o.text)
}

#[test]
fn a_short_line_loses_only_its_line_ending() {
    assert_eq!(clip_line("abc\r\n"), "abc");
    assert_eq!(clip_line("abc\n"), "abc");
    assert_eq!(clip_line("  keep indent"), "  keep indent");
}

#[test]
fn a_long_line_is_clipped_with_an_ellipsis() {
    let line = "x".repeat(MAX_LINE_CHARS + 50);
    let got = clip_line(&line);
    assert_eq!(got.chars().count(), MAX_LINE_CHARS + 1);
    assert!(got.ends_with('…'));
    assert_eq!(
        clip_line(&"y".repeat(MAX_LINE_CHARS)),
        "y".repeat(MAX_LINE_CHARS)
    );
}

#[tokio::test]
async fn matches_come_back_as_path_line_text_sorted_by_path_and_line() {
    let r = rig("search-basic").await;
    r.write("b.txt", "nothing\nneedle two\n");
    r.write("a.txt", "needle one\nskip\nneedle three\n");
    let (err, text) = find(&r, json!({"pattern": "needle"})).await;
    assert!(!err, "{text}");
    assert_eq!(
        text,
        "a.txt:1:needle one\na.txt:3:needle three\nb.txt:2:needle two"
    );
}

#[tokio::test]
async fn nothing_found_says_so() {
    let r = rig("search-none").await;
    r.write("a.txt", "hello");
    assert_eq!(
        find(&r, json!({"pattern": "zzz"})).await,
        (false, words::NO_MATCH.into())
    );
}

#[tokio::test]
async fn the_pattern_is_a_regular_expression() {
    let r = rig("search-regex").await;
    r.write("a.txt", "id=42\nid=x\n");
    let (_, text) = find(&r, json!({"pattern": r"id=\d+"})).await;
    assert_eq!(text, "a.txt:1:id=42");
}

#[tokio::test]
async fn case_is_ignored_only_when_asked() {
    let r = rig("search-case").await;
    r.write("a.txt", "Hello\n");
    assert_eq!(
        find(&r, json!({"pattern": "hello"})).await.1,
        words::NO_MATCH
    );
    let (_, text) = find(&r, json!({"pattern": "hello", "ignore_case": true})).await;
    assert_eq!(text, "a.txt:1:Hello");
}

#[tokio::test]
async fn a_glob_keeps_the_search_to_matching_files() {
    let r = rig("search-glob").await;
    r.write("a.rs", "target\n");
    r.write("b.txt", "target\n");
    r.write("sub/c.rs", "target\n");
    let (_, text) = find(&r, json!({"pattern": "target", "glob": "*.rs"})).await;
    assert_eq!(text, "a.rs:1:target\nsub/c.rs:1:target");
}

#[tokio::test]
async fn a_folder_or_a_single_file_can_be_the_place_to_search() {
    let r = rig("search-path").await;
    r.write("sub/in.txt", "word\n");
    r.write("out.txt", "word\n");
    let (_, dir) = find(&r, json!({"pattern": "word", "path": "sub"})).await;
    assert_eq!(dir, "sub/in.txt:1:word");
    let (_, file) = find(&r, json!({"pattern": "word", "path": "out.txt"})).await;
    assert_eq!(file, "out.txt:1:word");
}

#[tokio::test]
async fn a_bad_pattern_or_glob_is_an_error_that_says_why() {
    let r = rig("search-bad").await;
    r.write("a.txt", "x");
    let (err, text) = find(&r, json!({"pattern": "("})).await;
    assert!(err && text.starts_with("搜尋的樣式有誤"), "{text}");
    let (err, text) = find(&r, json!({"pattern": "x", "glob": "[a"})).await;
    assert!(err && text.starts_with("搜尋的樣式有誤"), "{text}");
}

#[tokio::test]
async fn the_pattern_is_required() {
    let r = rig("search-need").await;
    let (err, text) = find(&r, json!({})).await;
    assert!(err && text.starts_with(&words::need("pattern")), "{text}");
}

#[tokio::test]
async fn a_missing_path_suggests_something_alike() {
    let r = rig("search-missing").await;
    r.write("notes/a.txt", "x");
    let (err, text) = find(&r, json!({"pattern": "x", "path": "note"})).await;
    assert!(err && text.contains("notes"), "{text}");
}

#[tokio::test]
async fn the_data_folder_cannot_be_searched() {
    let r = rig("search-private").await;
    let data = r.db.path().parent().unwrap().to_str().unwrap().to_owned();
    assert_eq!(
        find(&r, json!({"pattern": "x", "path": data})).await,
        (true, words::SAFE_HOME.into())
    );
}

#[tokio::test]
async fn binary_files_and_git_folders_are_skipped_but_hidden_files_are_not() {
    let r = rig("search-skip").await;
    std::fs::write(r.path("bin.dat"), b"needle\0more").unwrap();
    r.write(".git/config", "needle\n");
    r.write(".env", "needle\n");
    let (_, text) = find(&r, json!({"pattern": "needle"})).await;
    assert_eq!(text, ".env:1:needle");
}

// FR-files-18
#[tokio::test]
async fn files_the_sandbox_hides_are_not_searched() {
    let r = rig("search-hide").await;
    r.write("secret.key", "needle\n");
    r.write("open.txt", "needle\n");
    let files = r.files.clone().with_hide(Arc::new(HideNamed("secret.key")));
    let tool = files
        .tools()
        .into_iter()
        .find(|t| t.name() == "search")
        .unwrap();
    let o = tool.run(json!({"pattern": "needle"}), r.ctx()).await;
    assert_eq!(o.text, "open.txt:1:needle");
}

#[tokio::test]
async fn too_many_matches_are_cut_with_a_note() {
    let r = rig("search-cap").await;
    let text: String = (0..MAX_LINES + 100).map(|_| "m\n").collect();
    r.write("many.txt", &text);
    let (err, got) = find(&r, json!({"pattern": "m"})).await;
    assert!(!err);
    assert!(
        got.contains(&words::search_cut(MAX_LINES)),
        "{}",
        &got[got.len() - 80..]
    );
}
