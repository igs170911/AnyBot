//! The rotating writer: lines, the size cap and the export order.

use super::*;

fn dir(name: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/server-tests")
        .join(format!("logs-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    d
}

#[test]
fn a_line_has_a_time_and_stays_on_one_line() {
    let logs = Logs::new(dir("line"));
    logs.line("request id=a\nsecond");
    let text = String::from_utf8(logs.export()).unwrap();
    assert_eq!(text.lines().count(), 1);
    assert!(text.contains("Z request id=a second"));
    assert_eq!(stamp(0), "1970-01-01T00:00:00Z");
}

#[test]
fn ids_are_unique() {
    let logs = Logs::new(dir("ids"));
    assert_ne!(logs.next_id(), logs.next_id());
}

// NFR-sys-25
#[test]
fn files_rotate_at_the_cap_and_the_oldest_go() {
    let logs = Logs::new(dir("rotate"));
    let big = "x".repeat(100_000);
    for i in 0..(KEEP * 12) {
        logs.line(&format!("{i} {big}"));
    }
    let files = fs::read_dir(logs.dir()).unwrap().count();
    assert_eq!(files, KEEP);
    for n in 0..KEEP {
        assert!(fs::metadata(logs.path(n)).unwrap().len() <= MAX_BYTES);
    }
    // the export runs oldest to newest and the newest line is last
    let text = String::from_utf8(logs.export()).unwrap();
    let last = text.lines().last().unwrap();
    assert!(last.contains(&format!(" {} ", KEEP * 12 - 1)));
    assert!(!text.contains(&format!("Z 0 {big}")));
}
