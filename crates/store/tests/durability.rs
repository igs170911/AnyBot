//! An acknowledged event must survive the process being killed.

use std::path::Path;
use std::process::Command;

use anybot_store::Db;

// NFR-chat-4, NFR-sec-4, FR-act-2, NFR-sys-9
#[tokio::test]
async fn acked_event_survives_kill() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/store-tests")
        .join(format!("kill-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    let out = Command::new(env!("CARGO_BIN_EXE_abort-after-append"))
        .arg(&dir)
        .output()
        .unwrap();
    assert!(!out.status.success(), "child must die by abort");
    let seq: u64 = String::from_utf8(out.stdout)
        .unwrap()
        .trim()
        .parse()
        .unwrap();

    let db = Db::open(&dir).unwrap();
    let got = db.read_since(seq - 1, 10).await.unwrap();
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].seq, seq);
    assert_eq!(got[0].data.body, "{\"text\":\"hello\"}");
}
