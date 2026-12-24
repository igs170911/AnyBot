//! Creating folders, renaming items, and uploading files inside a work folder.

use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use axum::http::{Method, StatusCode};
use proptest::prelude::*;
use serde_json::json;

use super::{create_dir, rename_item, valid_name, write_upload};
use crate::test_support::Client;

fn scratch(name: &str) -> PathBuf {
    let dir = anybot_store::scratch::path("workdir-ops", name);
    std::fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
}

fn never(_: &Path) -> bool {
    false
}

#[test]
fn bad_names_and_collisions_are_refused() {
    let base = scratch("bad-names");
    let root = base.join("work");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("taken.txt"), "keep").unwrap();

    for bad in [
        "",
        "   ",
        ".",
        "..",
        "a/b",
        "a\\b",
        "bad\0name",
        "line\nbreak",
    ] {
        assert_eq!(valid_name(bad), Err("workdir_bad_name"), "{bad:?}");
        assert_eq!(create_dir(&root, "", bad, &never), Err("workdir_bad_name"));
        assert_eq!(
            write_upload(&root, "", bad, b"x", &never),
            Err("workdir_bad_name")
        );
        assert_eq!(
            rename_item(&root, "taken.txt", bad, &never),
            Err("workdir_bad_name")
        );
    }
    assert_eq!(
        create_dir(&root, "", "taken.txt", &never),
        Err("workdir_exists")
    );
    assert_eq!(
        write_upload(&root, "", "taken.txt", b"overwrite", &never),
        Err("workdir_exists")
    );
    assert_eq!(std::fs::read(root.join("taken.txt")).unwrap(), b"keep");
}

#[test]
fn symlinks_to_outside_and_private_paths_cannot_be_written_or_renamed() {
    let base = scratch("symlinks");
    let root = base.join("work");
    let outside = base.join("outside");
    std::fs::create_dir_all(root.join("secret_dir")).unwrap();
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(outside.join("keep.txt"), "keep").unwrap();
    std::fs::write(root.join("secret_dir/master.key"), "k").unwrap();
    symlink(&outside, root.join("link")).unwrap();

    assert_eq!(
        create_dir(&root, "link", "pwn", &never),
        Err("workdir_outside")
    );
    assert_eq!(
        write_upload(&root, "link", "pwn.txt", b"x", &never),
        Err("workdir_outside")
    );
    assert_eq!(
        rename_item(&root, "link/keep.txt", "gone.txt", &never),
        Err("workdir_outside")
    );
    assert!(outside.join("keep.txt").exists() && !outside.join("pwn").exists());

    let private = |p: &Path| p.file_name().is_some_and(|n| n == "master.key");
    assert_eq!(
        write_upload(&root, "", "master.key", b"x", &private),
        Err("workdir_outside")
    );
    assert_eq!(
        rename_item(&root, "secret_dir", "moved", &private),
        Err("workdir_outside")
    );
    assert_eq!(
        rename_item(&root, "secret_dir/master.key", "x.key", &private),
        Err("workdir_outside")
    );
    assert!(root.join("secret_dir/master.key").exists());
}

fn piece() -> impl Strategy<Value = String> {
    prop_oneof![
        Just("..".to_owned()),
        Just(".".to_owned()),
        Just(String::new()),
        Just("link".to_owned()),
        Just("dir".to_owned()),
        Just("out".to_owned()),
        "[a-c]{1,2}",
    ]
}

// INV-workdir-2
proptest! {
    #[test]
    fn mkdir_rename_and_upload_never_escape_or_clobber_outside(
        dir_parts in proptest::collection::vec(piece(), 0..4),
        name in prop_oneof![
            Just("..".to_owned()),
            Just(".".to_owned()),
            Just("a/b".to_owned()),
            Just("keep.txt".to_owned()),
            "[a-z]{1,4}",
        ],
        absolute in any::<bool>(),
    ) {
        let base = scratch("prop");
        let root = base.join("work");
        let outside = base.join("outside");
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(root.join("dir")).unwrap();
        std::fs::create_dir_all(outside.join("out")).unwrap();
        std::fs::write(root.join("keep.txt"), "inside").unwrap();
        std::fs::write(outside.join("keep.txt"), "outside").unwrap();
        std::fs::write(outside.join("out/keep.txt"), "deep").unwrap();
        symlink(&outside, root.join("link")).unwrap();

        let mut dir = dir_parts.join("/");
        if absolute {
            dir = format!("/{dir}");
        }
        let _ = create_dir(&root, &dir, &name, &never);
        let _ = write_upload(&root, &dir, &name, b"new", &never);
        prop_assert_eq!(std::fs::read(root.join("keep.txt")).unwrap(), b"inside");
        let target = if dir.is_empty() {
            name
        } else {
            format!("{dir}/{name}")
        };
        let _ = rename_item(&root, &target, "keep.txt", &never);
        prop_assert_eq!(std::fs::read(root.join("keep.txt")).unwrap(), b"inside");
        let _ = rename_item(&root, &target, "renamed", &never);

        prop_assert_eq!(std::fs::read(outside.join("keep.txt")).unwrap(), b"outside");
        prop_assert_eq!(std::fs::read(outside.join("out/keep.txt")).unwrap(), b"deep");
        let _ = std::fs::remove_dir_all(&base);
    }
}

async fn setup_ops_bot(name: &str) -> (Client, i64, PathBuf) {
    let mut c = Client::fresh(name);
    c.post("/api/auth/setup", json!({"password": "longenough"}))
        .await;
    let work = scratch(name).join("work");
    let bot = c.post("/api/bots", json!({"name": "Ops"})).await;
    let id = bot.json["id"].as_i64().unwrap();
    let set = c
        .send(
            Method::PUT,
            &format!("/api/settings/bot.work_dir?bot={id}"),
            Some(json!({"value": work.to_str().unwrap()})),
            &[],
        )
        .await;
    assert_eq!(set.status, StatusCode::OK, "{}", set.text);
    (c, id, work)
}

#[tokio::test]
async fn routes_create_upload_rename_and_log_workdir_changed() {
    let (mut c, id, work) = setup_ops_bot("workdir-ops-routes").await;

    // mkdir creates the root work folder on first use too
    let r = c
        .post(
            "/api/workdir/mkdir",
            json!({"bot": id, "path": "", "name": "docs"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text);
    assert_eq!(r.json["path"], "docs");
    assert!(work.join("docs").is_dir());

    // duplicate mkdir -> 409
    let dup = c
        .post(
            "/api/workdir/mkdir",
            json!({"bot": id, "path": "", "name": "docs"}),
        )
        .await;
    assert_eq!(dup.status, StatusCode::CONFLICT);
    assert_eq!(dup.json["code"], "workdir_exists");

    // upload into docs/
    let up = c
        .send_bytes(
            Method::POST,
            &format!("/api/workdir/upload?bot={id}&path=docs&name=hello.txt"),
            b"hello world".to_vec(),
        )
        .await;
    assert_eq!(up.status, StatusCode::OK, "{}", up.text);
    assert_eq!(up.json["path"], "docs/hello.txt");
    assert_eq!(
        std::fs::read(work.join("docs/hello.txt")).unwrap(),
        b"hello world"
    );

    // duplicate upload -> 409 and existing file untouched
    let dup_up = c
        .send_bytes(
            Method::POST,
            &format!("/api/workdir/upload?bot={id}&path=docs&name=hello.txt"),
            b"overwrite".to_vec(),
        )
        .await;
    assert_eq!(dup_up.status, StatusCode::CONFLICT);
    assert_eq!(
        std::fs::read(work.join("docs/hello.txt")).unwrap(),
        b"hello world"
    );

    // rename file inside docs/
    let ren = c
        .post(
            "/api/workdir/rename",
            json!({"bot": id, "path": "docs/hello.txt", "name": "readme.txt"}),
        )
        .await;
    assert_eq!(ren.status, StatusCode::OK, "{}", ren.text);
    assert_eq!(ren.json["path"], "docs/readme.txt");
    assert!(!work.join("docs/hello.txt").exists());
    assert_eq!(
        std::fs::read(work.join("docs/readme.txt")).unwrap(),
        b"hello world"
    );

    // offline machine -> 409
    let off = c
        .post(
            "/api/workdir/mkdir",
            json!({"bot": id, "machine": "mac", "path": "", "name": "x"}),
        )
        .await;
    assert_eq!(off.status, StatusCode::CONFLICT);

    // events recorded
    let ev = c.db.read_since(0, 500).await.unwrap();
    let changed: Vec<_> = ev
        .iter()
        .filter(|e| e.data.kind == "workdir.changed")
        .collect();
    assert_eq!(changed.len(), 3);
    assert!(changed[0].data.body.contains("\"mkdir\""));
    assert!(changed[1].data.body.contains("\"upload\""));
    assert!(changed[2].data.body.contains("\"rename\""));
}

// What does not fit is refused with its own reason, and nothing is written
#[test]
fn the_root_itself_a_way_out_and_a_place_that_is_no_folder_are_refused() {
    let root = scratch("ops-refused").join("work");
    std::fs::create_dir_all(root.join("dir/secret")).unwrap();
    std::fs::write(root.join("file"), "x").unwrap();
    let private = |p: &Path| p.ends_with("secret");
    for (dir, why) in [
        ("..", "workdir_outside"),
        ("/etc", "workdir_outside"),
        ("none", "not_found_file"),
        ("file", "not_found_file"),
        ("dir/secret", "workdir_outside"),
    ] {
        assert_eq!(create_dir(&root, dir, "new", &private), Err(why), "{dir}");
        assert_eq!(write_upload(&root, dir, "new", b"x", &private), Err(why));
    }
    assert_eq!(
        create_dir(&root, "./dir", "new", &never),
        Ok("dir/new".to_owned())
    );
    for (path, name, why) in [
        (".", "new", "workdir_root"),
        ("none", "new", "not_found_file"),
        // a folder that holds something of AnyBot's own, and a name that is
        ("dir", "moved", "workdir_outside"),
        ("file", "secret", "workdir_outside"),
        ("file", "dir", "workdir_exists"),
    ] {
        let got = rename_item(&root, path, name, &private);
        assert_eq!(got.err(), Some(why), "{path} to {name}");
    }
    assert!(root.join("dir/secret").is_dir() && root.join("file").is_file());
    // a name the file system cannot hold
    let long = "é".repeat(127);
    let odd = write_upload(&root, "none/../..", &long, b"x", &never);
    assert_eq!(odd, Err("workdir_outside"));
}

#[tokio::test]
async fn a_bot_that_is_not_there_and_a_file_too_big_are_refused_over_http() {
    let (mut c, id, work) = setup_ops_bot("ops_refused_http").await;
    let make = json!({ "bot": 999, "path": "", "name": "a" });
    let r = c.post("/api/workdir/mkdir", make).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.text);
    let big = vec![0u8; super::MAX_FILE_BYTES + 1];
    let path = format!("/api/workdir/upload?bot={id}&path=&name=big.bin");
    let r = c.send_bytes(Method::POST, &path, big).await;
    assert_eq!(r.status, StatusCode::PAYLOAD_TOO_LARGE, "{}", r.text);
    assert!(!work.join("big.bin").exists());
}
