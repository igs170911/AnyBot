//! Updating AnyBot (FR-set-26, FR-set-27): the signed release list, getting
//! and checking a release's program, putting it in place of the running one,
//! and the marks that let a failed start go back to the program before.
//!
//! The release list is `latest.json` at the update source, signed with
//! Ed25519 in `latest.json.sig` (lower-case hex of the 64-byte signature of the
//! file's exact bytes). The key is built into the program ([`keys`]). A file is
//! the `anybot` program itself (the web pages are inside it), checked against
//! the SHA-256 in the list while it comes in. Nothing downloaded runs before
//! both checks pass; then it runs once with [`VERSION_ARG`] to say its version.
//!
//! The installer (#467) uses the same list: it can pick its file from
//! `latest.json` and compare the SHA-256 with `sha256sum`.

mod error;
mod fetch;
pub mod keys;
mod marks;
mod release;
pub mod sign_tool;
mod swap;
#[cfg(any(test, feature = "test-support"))]
pub mod test_support;

pub use error::{Error, Result};
pub use fetch::{Stage, fetch_file, fetch_pinned, fetch_release};
pub use keys::{PublicKey, trusted};
pub use marks::{
    Failed, Pending, clear_pending, read_pending, take_failed, write_failed, write_pending,
};
pub use release::{FileEntry, Release, Signed, newer, release_text, sign};
pub use swap::{BEFORE, check_runs, put_back, replace_exe};

/// The version of this program.
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");

/// The hidden argument that makes the program print its version and end:
/// how a downloaded program is tried before it takes over.
pub const VERSION_ARG: &str = "__anybot_version";

/// The folder under the data folder that holds the releases and the marks.
pub const DIR: &str = "updates";

/// This computer's system and processor, as the release list names them.
pub fn platform() -> (&'static str, &'static str) {
    (std::env::consts::OS, std::env::consts::ARCH)
}
