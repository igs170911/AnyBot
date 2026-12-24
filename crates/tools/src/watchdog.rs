//! The watchdog that ends a process group when AnyBot dies (commands and browsers, NFR-files-5).

use std::path::Path;
use std::process::Stdio;

/// The first argument that makes the AnyBot binary a watchdog instead of the app.
pub const WATCH_ARG: &str = "__anybot_watch";

/// Run `program __anybot_watch <pgid> <our pid>` in a group of its own; it ends group `pgid` when this process is gone.
pub fn start(program: &Path, pgid: i32) {
    let mut cmd = tokio::process::Command::new(program);
    cmd.arg(WATCH_ARG)
        .arg(pgid.to_string())
        .arg(std::process::id().to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if let Ok(mut child) = super::group::own(&mut cmd).spawn() {
        // reap it when it leaves
        tokio::spawn(async move {
            let _ = child.wait().await;
        });
    }
}

#[cfg(unix)]
#[cfg(test)]
mod tests {
    use super::*;

    /// A program that writes down the arguments it got. Written by a shell, so that this process never
    /// holds it open for writing (another test starting a program at that moment would make it "busy").
    fn note_taker(dir: &Path) -> std::path::PathBuf {
        let made = std::process::Command::new("sh")
            .current_dir(dir)
            .args(["-c", r#"printf '#!/bin/sh\necho "$@" > "$0.tmp" && mv "$0.tmp" "$0.args"\n' > prog && chmod +x prog"#])
            .status()
            .unwrap();
        assert!(made.success());
        dir.join("prog")
    }

    // NFR-files-5
    #[tokio::test]
    async fn it_runs_the_program_on_the_group_and_this_process_and_a_missing_one_is_ignored() {
        let dir = anybot_store::scratch::dir("tools-tests", "watchdog");
        let program = note_taker(&dir);
        start(Path::new("/nonexistent/anybot"), 41);
        start(&program, 42);
        let args = dir.join("prog.args");
        for _ in 0..1000 {
            if args.exists() {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        let want = format!("{WATCH_ARG} 42 {}\n", std::process::id());
        assert_eq!(std::fs::read_to_string(&args).unwrap(), want);
    }
}
