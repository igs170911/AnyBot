//! The folders the performance measurements run on. `target/perf-fixture/data` is the
//! real fixture (an old data folder imported by the server test `perf_fixture_build`);
//! it has chat messages but no tool results, so `perf_fixture_grow` makes
//! `target/perf-fixture/grown` from it by adding made-up tool results and blobs of
//! about the size and compressibility of real ones (words drawn at random from a
//! small vocabulary). Run by hand with `--ignored --nocapture`.

use std::path::{Path, PathBuf};

use rusqlite::params;

use crate::Db;
use crate::blobs::put_blob_in;

/// Tool results added by [`grow`], and the characters of each.
const RESULTS: i64 = 40_000;
const RESULT_CHARS: usize = 7_000;
/// Blobs added, and their characters.
const BLOBS: usize = 2_000;
const BLOB_CHARS: usize = 16_000;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/perf-fixture")
}

/// The real fixture.
pub(crate) fn real() -> PathBuf {
    root().join("data")
}

/// The real fixture with the made-up tool results.
pub(crate) fn grown() -> PathBuf {
    root().join("grown")
}

/// Bytes of the database file and its log.
pub(crate) fn db_bytes(dir: &Path) -> u64 {
    ["anybot.db", "anybot.db-wal"]
        .iter()
        .map(|n| std::fs::metadata(dir.join(n)).map_or(0, |m| m.len()))
        .sum()
}

/// Bytes of everything under `dir`.
pub(crate) fn tree_bytes(dir: &Path) -> u64 {
    let mut total = 0;
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        total += match e.metadata() {
            Ok(m) if m.is_dir() => tree_bytes(&e.path()),
            Ok(m) => m.len(),
            Err(_) => 0,
        };
    }
    total
}

/// Copy a data folder (the file, its log, the stored files, the blobs) to `to`.
pub(crate) fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let (src, dst) = (e.path(), to.join(e.file_name()));
        if e.metadata().unwrap().is_dir() {
            copy_tree(&src, &dst);
        } else if !e.file_name().to_string_lossy().ends_with("-shm") {
            std::fs::copy(&src, &dst).unwrap();
        }
    }
}

struct Words(u64);

impl Words {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// About `chars` characters of lines made of words of a 3,000-word vocabulary and numbers.
    fn text(&mut self, chars: usize) -> String {
        let mut out = String::with_capacity(chars + 16);
        while out.len() < chars {
            let r = self.next();
            let w = r % 3000;
            out.push_str(&format!(
                "w{:x}{} ",
                w * 2_654_435_761 % 100_003,
                "aeiou".as_bytes()[(w % 5) as usize] as char
            ));
            if r.is_multiple_of(11) {
                out.push_str(&format!("{} ", (r >> 20) % 10_000));
            }
            if r.is_multiple_of(13) {
                out.push('\n');
            }
        }
        out
    }
}

#[test]
#[ignore = "makes the grown measurement fixture from the real one; run by hand"]
fn perf_fixture_grow() {
    let to = grown();
    assert!(!to.exists(), "remove {to:?} first");
    copy_tree(&real(), &to);
    let db = Db::open(&to).unwrap();
    let mut words = Words(0x9E37_79B9_7F4A_7C15);
    let mut conn = rusqlite::Connection::open(db.path()).unwrap();
    conn.execute_batch("PRAGMA synchronous = OFF;").unwrap();
    let tx = conn.transaction().unwrap();
    let ins = |kind: &str, i: i64, body: String| {
        let (thread, task) = (1 + i % 2, i / 10);
        tx.execute(
            "INSERT INTO events (at_ms, bot_id, thread_id, turn_id, step, kind, actor, body, v)
             VALUES (?1, 1, ?2, ?3, ?4, ?5, 'bot', ?6, 1)",
            params![
                1_700_000_000_000 + i * 1000,
                thread,
                task,
                i % 10,
                kind,
                body
            ],
        )
        .unwrap();
    };
    for i in 0..RESULTS {
        if i % 10 == 0 {
            let text = format!("task number {} {}", i / 10, words.text(60));
            ins(
                "chat.user",
                i,
                serde_json::json!({ "text": text }).to_string(),
            );
            ins("turn.started", i, "{}".to_owned());
        }
        let call = serde_json::json!({ "id": format!("c{i}"), "name": "read_file", "kind": "read", "args": {} });
        ins("tool.call", i, call.to_string());
        let body = serde_json::json!({
            "id": format!("c{i}"), "name": "read_file", "outcome": "done",
            "text": words.text(RESULT_CHARS),
        })
        .to_string();
        ins("tool.finished", i, body);
        if i % 10 == 9 {
            ins("turn.ended", i, r#"{"outcome":"done"}"#.to_owned());
        }
    }
    tx.commit().unwrap();
    conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")
        .unwrap();
    for _ in 0..BLOBS {
        put_blob_in(&to.join("blobs"), words.text(BLOB_CHARS).as_bytes()).unwrap();
    }
    println!(
        "PERF grown fixture: db {} MB, folder {} MB",
        db_bytes(&to) >> 20,
        tree_bytes(&to) >> 20
    );
}
