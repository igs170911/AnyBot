//! Helpers shared by the tests of this crate.

use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};

use anybot_store::Db;

static COUNTER: AtomicU32 = AtomicU32::new(0);

/// A fresh database in its own directory under `target/`.
pub fn temp_db(name: &str) -> Db {
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/server-tests")
        .join(format!("{name}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    Db::open(&dir).unwrap()
}
