//! read_file, edit_file, list_dir, search, paths and long output.

use std::sync::Arc;

use serde_json::json;

use super::rig::{Rig, rig};
use crate::{Hide, data_dir, resolve_path, words};

#[tokio::test]
async fn read_file_numbers_lines_and_pages() {
    let r = rig("read").await;
    r.write("a.txt", "one\ntwo\nthree\nfour\n");
    let o = r.call("read_file", json!({ "path": "a.txt" })).await;
    assert!(!o.is_error, "{}", o.text);
    assert!(o.text.contains("     1\tone") && o.text.contains("     4\tfour"));
    let o = r
        .call(
            "read_file",
            json!({ "path": "a.txt", "offset": 2, "limit": 2 }),
        )
        .await;
    assert!(o.text.contains("     2\ttwo") && o.text.contains("     3\tthree"));
    assert!(!o.text.contains("one") && !o.text.contains("four\n"));
    assert!(o.text.contains(&words::more_lines(4, 2, 3)));
    // the same file by an absolute path with a ..
    let weird = format!("{}/x/../a.txt", r.work.display());
    assert!(!r.call("read_file", json!({ "path": weird })).await.is_error);
    r.write("empty.txt", "");
    let o = r.call("read_file", json!({ "path": "empty.txt" })).await;
    assert_eq!(o.text, words::EMPTY_FILE);
}

#[tokio::test]
async fn read_file_refuses_what_it_cannot_read() {
    let r = rig("read-bad").await;
    let o = r.call("read_file", json!({ "path": "nope" })).await;
    assert!(
        o.is_error && o.text.starts_with(&words::missing("nope")),
        "{}",
        o.text
    );
    std::fs::create_dir_all(r.path("d")).unwrap();
    assert!(r.call("read_file", json!({ "path": "d" })).await.is_error);
    std::fs::write(r.path("bin"), b"abc\0def").unwrap();
    let o = r.call("read_file", json!({ "path": "bin" })).await;
    assert_eq!(o.text, words::NOT_TEXT);
    std::fs::write(r.path("big"), vec![b'a'; 9 * 1024 * 1024]).unwrap();
    let o = r.call("read_file", json!({ "path": "big" })).await;
    assert_eq!(o.text, words::too_big(9, 8));
    // AnyBot's own data is not for the model
    let secret = data_dir(&r.db).join("anybot.db");
    let o = r
        .call("read_file", json!({ "path": secret.to_str().unwrap() }))
        .await;
    assert_eq!(o.text, words::SAFE_HOME);
    assert!(r.call("read_file", json!({})).await.is_error);
}

#[tokio::test]
async fn edit_file_replaces_exactly_one_piece() {
    let r = rig("edit").await;
    r.write("f.txt", "alpha\nbeta\ngamma\nbeta2\n");
    let o = r
        .call(
            "edit_file",
            json!({ "path": "f.txt", "old_text": "alpha", "new_text": "ALPHA" }),
        )
        .await;
    assert!(!o.is_error, "{}", o.text);
    assert_eq!(
        std::fs::read_to_string(r.path("f.txt")).unwrap(),
        "ALPHA\nbeta\ngamma\nbeta2\n"
    );
    let detail = o.detail.unwrap();
    assert_eq!(detail["kind"], "diff");
    assert_eq!(
        (detail["added"].as_u64(), detail["removed"].as_u64()),
        (Some(1), Some(1))
    );
    let diff = detail["diff"].as_str().unwrap();
    assert!(diff.contains("-alpha") && diff.contains("+ALPHA"), "{diff}");
    // twice: refused, file untouched
    let o = r
        .call(
            "edit_file",
            json!({ "path": "f.txt", "old_text": "beta", "new_text": "x" }),
        )
        .await;
    assert!(
        o.is_error && o.text.contains("2 次") && o.text.contains("第 "),
        "{}",
        o.text
    );
    let o = r
        .call(
            "edit_file",
            json!({ "path": "f.txt", "old_text": "zzz", "new_text": "x" }),
        )
        .await;
    assert!(o.is_error && o.text.contains("read_file"), "{}", o.text);
    assert!(
        std::fs::read_to_string(r.path("f.txt"))
            .unwrap()
            .contains("beta2")
    );
}

// FR-files-19
#[tokio::test]
async fn edit_file_creates_overwrites_and_keeps_the_old_content_once_per_turn() {
    let r = rig("edit-new").await;
    let o = r
        .call(
            "edit_file",
            json!({ "path": "sub/new.txt", "old_text": "", "new_text": "hi\n" }),
        )
        .await;
    assert!(
        !o.is_error && o.text == words::created("sub/new.txt", 1),
        "{}",
        o.text
    );
    assert_eq!(
        std::fs::read_to_string(r.path("sub/new.txt")).unwrap(),
        "hi\n"
    );
    assert_eq!(o.detail.unwrap()["created"], true);
    for text in ["second\n", "third\n"] {
        let o = r
            .call(
                "edit_file",
                json!({ "path": "sub/new.txt", "old_text": "", "new_text": text }),
            )
            .await;
        assert!(!o.is_error);
    }
    // the content from before the turn's first change is kept, once
    let backup = super::super::edit::backup_path(&r.db, 1, &r.path("sub/new.txt"));
    assert_eq!(std::fs::read_to_string(backup).unwrap(), "");
    r.write("keep.txt", "before\n");
    r.call(
        "edit_file",
        json!({ "path": "keep.txt", "old_text": "before", "new_text": "mid" }),
    )
    .await;
    r.call(
        "edit_file",
        json!({ "path": "keep.txt", "old_text": "mid", "new_text": "after" }),
    )
    .await;
    let backup = super::super::edit::backup_path(&r.db, 1, &r.path("keep.txt"));
    assert_eq!(std::fs::read_to_string(backup).unwrap(), "before\n");
}

// FR-files-18
#[tokio::test]
async fn list_dir_puts_folders_first_and_hides_private_files() {
    let r = rig("list").await;
    r.write("b.txt", "x");
    r.write("a.txt", "xx");
    r.write("zdir/in.txt", "x");
    r.write("credentials.json", "{}");
    let o = r.call("list_dir", json!({})).await;
    let lines: Vec<&str> = o.text.lines().collect();
    assert_eq!(lines[0], "zdir/");
    assert!(lines[1].starts_with("a.txt") && lines[2].starts_with("b.txt"));
    assert!(!o.text.contains("credentials"));
    std::fs::create_dir_all(r.path("empty")).unwrap();
    assert_eq!(
        r.call("list_dir", json!({ "path": "empty" })).await.text,
        words::EMPTY_DIR
    );
    assert!(
        r.call("list_dir", json!({ "path": "a.txt" }))
            .await
            .is_error
    );
    assert!(r.call("list_dir", json!({ "path": "nope" })).await.is_error);
}

struct HideSsh;

impl Hide for HideSsh {
    fn hidden(&self, _bot: i64, path: &std::path::Path) -> bool {
        path.components().any(|c| c.as_os_str() == ".ssh")
    }
}

fn hiding(r: &mut Rig) {
    r.files = r.files.clone().with_hide(Arc::new(HideSsh));
}

// FR-files-18
#[tokio::test]
async fn search_finds_lines_and_leaves_out_what_is_hidden() {
    let mut r = rig("search").await;
    r.write("src/a.rs", "fn main() {}\n// BEGIN OPENSSH here\n");
    r.write("src/b.txt", "begin openssh lower\n");
    r.write(".ssh/id_rsa", "BEGIN OPENSSH PRIVATE KEY\n");
    r.write("credentials.json", "BEGIN OPENSSH in credentials\n");
    r.write(".git/config", "BEGIN OPENSSH in git\n");
    std::fs::write(r.path("bin.dat"), b"BEGIN OPENSSH\0binary").unwrap();
    hiding(&mut r);
    let o = r
        .call("search", json!({ "pattern": "BEGIN OPENSSH" }))
        .await;
    assert!(!o.is_error, "{}", o.text);
    assert_eq!(o.text, "src/a.rs:2:// BEGIN OPENSSH here", "{}", o.text);
    let o = r
        .call(
            "search",
            json!({ "pattern": "begin openssh", "ignore_case": true, "glob": "*.txt" }),
        )
        .await;
    assert_eq!(o.text, "src/b.txt:1:begin openssh lower");
    let o = r.call("search", json!({ "pattern": "zzzz" })).await;
    assert_eq!(o.text, words::NO_MATCH);
    assert!(r.call("search", json!({ "pattern": "(" })).await.is_error);
    // not inside AnyBot's own data either
    let data = data_dir(&r.db);
    let o = r
        .call(
            "search",
            json!({ "pattern": "x", "path": data.to_str().unwrap() }),
        )
        .await;
    assert_eq!(o.text, words::SAFE_HOME);
}

#[tokio::test]
async fn search_skips_what_git_ignores_and_caps_the_lines() {
    let r = rig("search-cap").await;
    r.write(".gitignore", "ignored/\n");
    r.write("ignored/x.txt", "needle\n");
    let many: String = (0..2500).map(|i| format!("needle {i}\n")).collect();
    r.write("many.txt", &many);
    std::fs::create_dir_all(r.path(".git")).unwrap();
    let o = r.call("search", json!({ "pattern": "needle" })).await;
    assert!(!o.text.contains("ignored/"));
    // 2000 lines are more than the model gets at once: head, tail and a pointer
    assert!(o.text.contains("read_result") && o.text.contains("many.txt:1:needle 0"));
    assert!(
        o.text.trim_end().ends_with(&words::search_cut(2000)),
        "{}",
        &o.text[o.text.len() - 80..]
    );
}

#[tokio::test]
async fn paths_are_made_real() {
    let r = rig("paths").await;
    std::fs::create_dir_all(r.path("real")).unwrap();
    std::os::unix::fs::symlink(r.path("real"), r.path("link")).unwrap();
    let p = resolve_path(&r.db, r.bot, "link/../real/new.txt")
        .await
        .unwrap();
    assert_eq!(p, r.work.join("real/new.txt"));
    // `..` after a link leaves where the link points, as the system does (and the gate)
    std::fs::create_dir_all(r.path("real/sub")).unwrap();
    std::os::unix::fs::symlink(r.path("real/sub"), r.path("deep")).unwrap();
    let p = resolve_path(&r.db, r.bot, "deep/../x.txt").await.unwrap();
    assert_eq!(p, r.work.join("real/x.txt"));
    let home = std::env::home_dir().unwrap();
    let same = anybot_tools::paths::real_path("deep/../x.txt", &home, &r.work);
    assert_eq!(p, same);
    // a link into AnyBot's own folder is followed, then refused
    std::os::unix::fs::symlink(data_dir(&r.db), r.path("own")).unwrap();
    let o = r
        .call("read_file", json!({ "path": "own/anybot.db" }))
        .await;
    assert!(
        o.is_error && o.text.contains(words::SAFE_HOME),
        "{}",
        o.text
    );
    let o = r
        .call("read_file", json!({ "path": "real/../own/anybot.db" }))
        .await;
    assert!(
        o.is_error && o.text.contains(words::SAFE_HOME),
        "{}",
        o.text
    );
    let p = resolve_path(&r.db, r.bot, "link/file.txt").await.unwrap();
    assert_eq!(p, r.work.join("real/file.txt"));
    let p = resolve_path(&r.db, r.bot, "/usr/share/../lib/hosts")
        .await
        .unwrap();
    assert_eq!(p, std::path::PathBuf::from("/usr/lib/hosts"));
}

// FR-files-1
#[tokio::test]
async fn the_default_work_folder_is_named_after_the_bot() {
    let r = rig("default-dir").await;
    let target = anybot_store::Target::Bot(r.bot);
    r.db.reset_setting("bot.work_dir", target, "test")
        .await
        .unwrap();
    let dir = crate::work_dir(&r.db, r.bot, None).await.unwrap();
    assert!(
        dir.ends_with(std::path::Path::new("AnyBot").join("測試")),
        "{dir:?}"
    );
}

// FR-files-9
#[tokio::test]
async fn long_output_keeps_head_and_tail_and_the_whole_is_readable() {
    let r = rig("long").await;
    let text: String = (1..=9000).map(|i| format!("line{i}\n")).collect();
    r.write("big.txt", &text);
    let o = r.call("shell", json!({ "command": "cat big.txt" })).await;
    assert!(!o.is_error);
    assert!(o.text.contains("line1\n") && o.text.contains("line9000"));
    assert!(!o.text.contains("line4500\n"));
    let at = o.text.find("id=").unwrap();
    let id: u64 = o.text[at + 3..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .unwrap();
    let rr = anybot_tools::Toolbox::default()
        .with_tools(r.files.tools())
        .find("read_result")
        .unwrap();
    let back = rr.run(json!({ "id": id }), r.ctx()).await;
    assert!(!back.is_error && back.text.contains("line1\n") && back.text.chars().count() < 20_300);
    let more = rr.run(json!({ "id": id, "offset": 20_000 }), r.ctx()).await;
    assert!(more.text.contains("line"));
    assert!(!more.text.starts_with(&back.text[..50]));
}

// NFR-gate-1, NFR-files-6, NFR-sys-15
#[tokio::test]
async fn no_tool_acts_without_a_permit_that_checks() {
    let r = rig("no-permit").await;
    r.write("a.txt", "keep");
    let shut = crate::Files::new(r.vault.clone());
    let refused = |name: &str| shut.tools().into_iter().find(|t| t.name() == name).unwrap();
    let edit = json!({ "path": "a.txt", "old_text": "keep", "new_text": "gone" });
    let o = refused("edit_file").run(edit, r.ctx()).await;
    assert!(o.is_error && o.text.contains("憑證"), "{}", o.text);
    assert_eq!(std::fs::read_to_string(r.path("a.txt")).unwrap(), "keep");
    let sh = json!({ "command": "touch made.txt" });
    assert!(refused("shell").run(sh, r.ctx()).await.is_error);
    assert!(!r.path("made.txt").exists());
    let names: Vec<String> = shut.tools().iter().map(|t| t.name().to_owned()).collect();
    for n in [
        "read_file",
        "send_file",
        "terminal",
        "vault_list",
        "read_result",
    ] {
        assert!(names.contains(&n.to_owned()), "{n}");
        assert!(
            refused(n)
                .run(json!({}), r.ctx())
                .await
                .text
                .contains("憑證"),
            "{n}"
        );
    }
}
