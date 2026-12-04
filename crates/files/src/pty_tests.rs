//! Tests of the virtual terminal: what runs in it, what the screen shows and what typing does.

use std::time::{Duration, Instant};

use super::{Pty, Started, spawn};
use std::path::Path;

fn start(argv: &[&str], strip: &[&str], env: &[(&str, &str)]) -> Result<Started, String> {
    let argv: Vec<String> = argv.iter().map(|s| (*s).to_owned()).collect();
    let strip: Vec<String> = strip.iter().map(|s| (*s).to_owned()).collect();
    let env: Vec<(String, String)> = env
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect();
    spawn(&argv, Path::new("/usr"), &strip, &env)
}

fn sh(script: &str) -> Started {
    start(&["/bin/sh", "-c", script], &[], &[]).unwrap()
}

async fn ends(s: &mut Started) -> i32 {
    let end = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(c) = *s.exit.borrow() {
            return c;
        }
        assert!(Instant::now() < end, "the command did not end");
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
}

async fn shows(p: &Pty, want: &str) {
    let end = Instant::now() + Duration::from_secs(10);
    while !p.screen_text().contains(want) {
        assert!(
            Instant::now() < end,
            "never showed {want:?}: {:?}",
            p.screen_text()
        );
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
}

#[tokio::test]
async fn the_screen_shows_what_the_command_printed_and_the_exit_code_comes_back() {
    let mut s = sh("echo hello; echo world; exit 3");
    assert_eq!(ends(&mut s).await, 3);
    assert_eq!(s.pty.screen_text(), "hello\nworld");
}

#[tokio::test]
async fn an_empty_command_is_refused() {
    let err = start(&[], &[], &[]).err().unwrap();
    assert_eq!(err, "no command");
}

#[tokio::test]
async fn a_program_that_is_not_there_is_an_error() {
    assert!(start(&["/no/such/program"], &[], &[]).is_err());
}

#[tokio::test]
async fn the_command_runs_in_its_work_folder_with_a_terminal_type() {
    let mut s = sh("pwd; echo $TERM");
    ends(&mut s).await;
    assert_eq!(s.pty.screen_text(), "/usr\nxterm-256color");
}

// FR-files-5
#[tokio::test]
async fn added_variables_are_set_and_stripped_ones_are_gone() {
    let mut s = start(
        &["/bin/sh", "-c", "echo [$MINE] [${HOME-unset}]"],
        &["HOME"],
        &[("MINE", "yes")],
    )
    .unwrap();
    ends(&mut s).await;
    assert_eq!(s.pty.screen_text(), "[yes] [unset]");
}

#[tokio::test]
async fn the_command_leads_its_own_process_group() {
    let mut s = sh("exit 0");
    assert!(s.pgid > 0);
    ends(&mut s).await;
}

// FR-files-15
#[tokio::test]
async fn typed_bytes_reach_the_program_as_if_typed() {
    let mut s = start(&["/bin/sh", "-c", "read x; echo got-$x"], &[], &[]).unwrap();
    s.pty.send(b"abc\r").unwrap();
    shows(&s.pty, "got-abc").await;
    assert_eq!(ends(&mut s).await, 0);
}

#[tokio::test]
async fn trailing_blanks_and_empty_lines_are_trimmed_from_the_screen() {
    let mut s = sh("printf 'a   \\n\\n\\nb   \\n\\n'");
    ends(&mut s).await;
    assert_eq!(s.pty.screen_text(), "a\n\n\nb");
}

#[tokio::test]
async fn a_command_ended_by_a_signal_reports_a_failure_code() {
    let mut s = sh("kill -9 $$");
    assert_ne!(ends(&mut s).await, 0);
}
