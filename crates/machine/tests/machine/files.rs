//! The real file and command tools on a hand: read, run a command, and send a file back to the host.

use std::time::{Duration, Instant};

use anybot_files::Files;
use anybot_machine::Timing;
use anybot_store::{Target, machine_ref};
use anybot_tools::ToolOutput;
use serde_json::json;

use super::support::{Connected, connected_with, ok};

/// A hand whose tools are the real ones, working in a folder of its own.
async fn with_files(name: &str) -> (Connected, std::path::PathBuf) {
    let c = connected_with(name, Timing::default(), |check| {
        let vault =
            anybot_store::Vault::for_data_dir(std::path::Path::new("/nonexistent-machine-test"));
        Files::new(vault).with_permit_check(check).tools()
    })
    .await;
    let work = std::path::PathBuf::from(format!("{}-work", c._hand.dir.display()));
    anybot_store::scratch::track(&work);
    ok(std::fs::create_dir_all(&work), "work folder");
    let work = ok(work.canonicalize(), "work path");
    let shown = work.to_string_lossy().into_owned();
    ok(
        c._hand
            .db
            .set_setting("bot.work_dir", Target::Bot(c.bot), json!(shown), "test")
            .await,
        "set the work folder",
    );
    (c, work)
}

async fn call(c: &Connected, tool: &str, args: serde_json::Value, id: &str) -> ToolOutput {
    let (ctx, _stop) = c.ctx(id);
    c.rig.hub.call(c.machine, tool, args, ctx).await
}

// FR-mach-8, FR-mach-11
#[tokio::test]
async fn a_file_is_read_and_a_command_runs_on_the_hand_not_the_host() {
    let (c, work) = with_files("files-run").await;
    std::fs::write(work.join("hello.txt"), "hello from the hand").unwrap();
    let read = call(
        &c,
        "read_file",
        json!({"path": "hello.txt", "machine": "2"}),
        "r1",
    )
    .await;
    assert!(read.text.contains("hello from the hand"), "{}", read.text);
    let pwd = call(&c, "shell", json!({"command": "pwd"}), "r2").await;
    assert!(pwd.text.contains(work.to_str().unwrap()), "{}", pwd.text);
    let missing = call(&c, "read_file", json!({"path": "nope.txt"}), "r3").await;
    assert!(missing.is_error);
}

// FR-out-1
#[tokio::test]
async fn send_file_brings_the_hands_file_into_the_hosts_files() {
    let (c, work) = with_files("files-send").await;
    let bytes: Vec<u8> = (0..700_000u32).map(|i| (i % 251) as u8).collect();
    std::fs::write(work.join("data.bin"), &bytes).unwrap();
    let out = call(&c, "send_file", json!({"path": "data.bin"}), "s1").await;
    assert!(!out.is_error, "{}", out.text);
    let id = out.detail.as_ref().unwrap()["file"]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let row = c.rig.db.get_file(&id).await.unwrap().unwrap();
    assert_eq!(row.machine, machine_ref(c.machine));
    assert_eq!(row.bytes, 700_000);
    assert_eq!(std::fs::read(c.rig.db.file_path(&row)).unwrap(), bytes);
    // an empty file and a folder travel too
    std::fs::write(work.join("empty.txt"), "").unwrap();
    assert!(
        !call(&c, "send_file", json!({"path": "empty.txt"}), "s2")
            .await
            .is_error
    );
    std::fs::create_dir_all(work.join("dir")).unwrap();
    std::fs::write(work.join("dir/a.txt"), "a").unwrap();
    assert!(
        !call(&c, "send_file", json!({"path": "dir"}), "s3")
            .await
            .is_error
    );
    // a file that is not there is an error, not a file
    assert!(
        call(&c, "send_file", json!({"path": "nope"}), "s4")
            .await
            .is_error
    );
}

// NFR-out-1: timing, so it only means something on a quiet machine: `cargo test -p anybot-machine --test machine -- --ignored`
#[tokio::test]
#[ignore = "timing: run alone on a quiet machine"]
async fn a_50_mb_file_arrives_within_5_seconds() {
    let (c, work) = with_files("files-big").await;
    let chunk: Vec<u8> = (0..1_048_576u32).map(|i| (i % 253) as u8).collect();
    let mut all = Vec::with_capacity(50 * chunk.len());
    for _ in 0..50 {
        all.extend_from_slice(&chunk);
    }
    std::fs::write(work.join("big.bin"), &all).unwrap();
    // the other tests share the machine: the better of two tries is the speed of the transfer itself
    let mut best = Duration::MAX;
    for n in 0..2 {
        let began = Instant::now();
        let out = call(
            &c,
            "send_file",
            json!({"path": "big.bin"}),
            &format!("b{n}"),
        )
        .await;
        assert!(!out.is_error, "{}", out.text);
        best = best.min(began.elapsed());
        if best < Duration::from_secs(5) {
            break;
        }
    }
    assert!(best < Duration::from_secs(5), "{best:?}");
}
