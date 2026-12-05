//! Helpers shared by the tests of this crate.

use std::path::PathBuf;

/// A fresh folder under `target/store-tests`, removed when the test is over (kept if it failed).
pub fn temp_dir(name: &str) -> PathBuf {
    crate::scratch::dir("store-tests", name)
}
