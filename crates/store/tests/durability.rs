//! An acknowledged event must survive the process being killed.

use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};

use anybot_store::Db;

// NFR-chat-4, NFR-sec-4, FR-act-2, NFR-sys-9
#[tokio::test]
async fn acked_event_survives_kill() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/store-tests")
        .join(format!("kill-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    let mut child = Command::new(env!("CARGO_BIN_EXE_abort-after-append"))
        .arg(&dir)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut line = String::new();
    BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    child.kill().unwrap();
    assert!(
        !child.wait().unwrap().success(),
        "child must die by the kill"
    );
    let seq: u64 = line.trim().parse().unwrap();

    let db = Db::open(&dir).unwrap();
    let got = db.read_since(seq - 1, 10).await.unwrap();
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].seq, seq);
    assert_eq!(got[0].data.body, "{\"text\":\"hello\"}");
    drop(db);
    // passed: leave nothing behind (a failed run keeps the folder for debugging)
    let _ = std::fs::remove_dir_all(&dir);
}
