//! The watchdog that ends a process group when AnyBot dies (commands and browsers, NFR-files-5).

use std::path::Path;
use std::process::Stdio;

/// The first argument that makes the AnyBot binary a watchdog instead of the app.
pub const WATCH_ARG: &str = "__anybot_watch";

/// Run `program __anybot_watch <pgid> <our pid>` in a group of its own; it ends group `pgid` when this process is gone.
pub fn start(program: &Path, pgid: i32) {
    let child = tokio::process::Command::new(program)
        .arg(WATCH_ARG)
        .arg(pgid.to_string())
        .arg(std::process::id().to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn();
    if let Ok(mut child) = child {
        // reap it when it leaves
        tokio::spawn(async move {
            let _ = child.wait().await;
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_missing_program_is_ignored() {
        start(Path::new("/nonexistent/anybot"), 1);
    }
}
