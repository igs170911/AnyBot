//! Deleting from a work folder never leaves it.

use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use axum::http::StatusCode;
use proptest::prelude::*;
use serde_json::json;

use super::remove_all;
use crate::test_support::Client;

fn scratch(name: &str) -> PathBuf {
    let dir = anybot_store::scratch::path("workdir-delete", name);
    std::fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
}

fn never(_: &Path) -> bool {
    false
}

#[test]
fn a_link_goes_but_never_what_it_points_at() {
    let base = scratch("links");
    let root = base.join("work");
    let outside = base.join("outside");
    std::fs::create_dir_all(root.join("dir")).unwrap();
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(outside.join("keep.txt"), "keep").unwrap();
    symlink(&outside, root.join("link")).unwrap();
    symlink(&outside, root.join("dir/inner")).unwrap();
    let r = remove_all(&root, &["link".into(), "dir".into()], &never);
    assert_eq!(r, [Ok(()), Ok(())]);
    assert!(!root.join("link").exists() && !root.join("dir").exists());
    assert_eq!(std::fs::read(outside.join("keep.txt")).unwrap(), b"keep");
}

#[test]
fn the_folder_itself_and_the_outside_are_refused() {
    let base = scratch("refuse");
    let root = base.join("work");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(base.join("outside.txt"), "x").unwrap();
    let asked: Vec<String> = ["", ".", "./", "..", "../outside.txt", "a/../../outside.txt"]
        .iter()
        .map(|s| (*s).to_owned())
        .chain([base.join("outside.txt").display().to_string()])
        .collect();
    for r in remove_all(&root, &asked, &never) {
        assert!(r.is_err(), "{r:?}");
    }
    assert!(root.exists() && base.join("outside.txt").exists());
}

#[test]
fn private_files_and_folders_holding_them_stay() {
    let base = scratch("private");
    let root = base.join("work");
    std::fs::create_dir_all(root.join("a")).unwrap();
    std::fs::write(root.join("a/master.key"), "k").unwrap();
    let private = |p: &Path| p.file_name().is_some_and(|n| n == "master.key");
    let r = remove_all(&root, &["a".into(), "a/master.key".into()], &private);
    assert_eq!(r, [Err("workdir_outside"), Err("workdir_outside")]);
    assert!(root.join("a/master.key").exists());
}

fn piece() -> impl Strategy<Value = String> {
    prop_oneof![
        Just("..".to_owned()),
        Just(".".to_owned()),
        Just(String::new()),
        Just("out".to_owned()),
        Just("link".to_owned()),
        Just("dir".to_owned()),
        "[a-c]{1,2}",
    ]
}

// INV-workdir-1
proptest! {
    #[test]
    fn deleting_never_touches_anything_outside_the_work_folder(
        parts in proptest::collection::vec(piece(), 0..5),
        absolute in any::<bool>(),
    ) {
        let base = scratch("prop");
        let root = base.join("work");
        let outside = base.join("outside");
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(root.join("dir")).unwrap();
        std::fs::create_dir_all(outside.join("out")).unwrap();
        std::fs::write(outside.join("out/keep.txt"), "keep").unwrap();
        std::fs::write(base.join("beside.txt"), "beside").unwrap();
        symlink(&outside, root.join("link")).unwrap();
        symlink(&outside, root.join("dir/link")).unwrap();
        let mut raw = parts.join("/");
        if absolute {
            raw = format!("/{raw}");
        }
        let r = remove_all(&root, &[raw.clone()], &never);
        // the folder itself and everything outside are still there
        prop_assert!(root.is_dir(), "{raw:?} {r:?}");
        prop_assert!(outside.join("out/keep.txt").exists(), "{raw:?} {r:?}");
        prop_assert!(base.join("beside.txt").exists(), "{raw:?} {r:?}");
        let _ = std::fs::remove_dir_all(&base);
    }
}

#[tokio::test]
async fn the_route_deletes_files_and_folders_and_tells_each_result() {
    let mut c = Client::fresh("workdir-delete-route");
    c.post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    let work = scratch("route").join("work");
    std::fs::create_dir_all(work.join("sub/deeper")).unwrap();
    std::fs::write(work.join("a.txt"), "a").unwrap();
    std::fs::write(work.join("b.txt"), "b").unwrap();
    std::fs::write(work.join("sub/deeper/c.txt"), "c").unwrap();
    let bot = c.post("/api/bots", json!({"name": "Del"})).await;
    let id = bot.json["id"].as_i64().unwrap();
    let r = c
        .send(
            axum::http::Method::PUT,
            &format!("/api/settings/bot.work_dir?bot={id}"),
            Some(json!({"value": work.to_str().unwrap()})),
            &[],
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    let r = c
        .post(
            "/api/workdir/delete",
            json!({"bot": id, "paths": ["a.txt", "sub", "missing", "..", ""]}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    let res = r.json["results"].as_array().unwrap();
    assert_eq!(res[0]["ok"], true);
    assert_eq!(res[1]["ok"], true);
    assert_eq!(res[2]["code"], "not_found_file");
    assert_eq!(res[3]["code"], "workdir_outside");
    assert_eq!(res[4]["code"], "workdir_root");
    assert!(!work.join("a.txt").exists() && !work.join("sub").exists());
    assert!(work.join("b.txt").exists());
    let ev = c.db.read_since(0, 500).await.unwrap();
    let mine: Vec<_> = ev
        .iter()
        .filter(|e| e.data.kind == "workdir.deleted")
        .collect();
    assert_eq!(mine.len(), 1);
    assert_eq!(mine[0].data.bot_id, Some(id));
    assert!(mine[0].data.body.contains("a.txt") && !mine[0].data.body.contains("missing"));
    for bad in [
        json!({"bot": id, "paths": []}),
        json!({"bot": id, "paths": vec!["x"; 501]}),
    ] {
        let r = c.post("/api/workdir/delete", bad).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST);
    }
    let r = c
        .post(
            "/api/workdir/delete",
            json!({"bot": id, "machine": "build", "paths": ["b.txt"]}),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    assert!(work.join("b.txt").exists());
}
