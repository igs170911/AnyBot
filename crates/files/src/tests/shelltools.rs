//! shell, background commands, process groups, the virtual terminal.

use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::json;

use super::rig::{Rig, alive, rig, rig_with};
use crate::{Sandbox, SandboxCall, words};

async fn pids(r: &Rig, file: &str) -> Vec<i32> {
    for _ in 0..100 {
        if let Ok(t) = std::fs::read_to_string(r.path(file)) {
            let v: Vec<i32> = t
                .split_whitespace()
                .filter_map(|s| s.parse().ok())
                .collect();
            if v.len() >= 3 {
                return v;
            }
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("no pids written");
}

/// A command that starts a child, which starts another, and records their pids.
const TREE: &str = "sh -c 'sleep 300 & echo $! >> pids; sh -c \"sleep 301 & echo \\$! >> pids; wait\" & echo $! >> pids; wait'";

async fn gone(pids: &[i32]) -> bool {
    let end = Instant::now() + Duration::from_secs(2);
    while Instant::now() < end {
        if pids.iter().all(|p| !alive(*p)) {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    false
}

// FR-files-3, FR-files-8
#[tokio::test]
async fn shell_runs_in_the_work_folder_with_stdin_closed() {
    let r = rig("sh-basic").await;
    let o = r
        .call("shell", json!({ "command": "pwd; echo err >&2" }))
        .await;
    assert!(!o.is_error, "{}", o.text);
    assert!(o.text.contains(r.work.to_str().unwrap()) && o.text.contains("err"));
    // a program that waits for input ends at once
    let t = Instant::now();
    let o = r
        .call("shell", json!({ "command": "cat; echo after" }))
        .await;
    assert!(o.text.contains("after") && t.elapsed() < Duration::from_secs(5));
    assert_eq!(
        r.call("shell", json!({ "command": "true" })).await.text,
        words::NO_OUTPUT
    );
    let o = r
        .call("shell", json!({ "command": "echo out; exit 3" }))
        .await;
    assert!(o.is_error && o.text.starts_with(&words::exit_code(3)) && o.text.contains("out"));
    assert!(r.call("shell", json!({})).await.is_error);
}

// FR-files-5, NFR-files-6
#[tokio::test]
async fn key_like_variables_are_taken_out_of_the_environment() {
    let r = rig("sh-env").await;
    // HOME stands in for a key: the list is a setting
    let o = r
        .call("shell", json!({ "command": "echo ${HOME:-gone}" }))
        .await;
    assert_ne!(o.text.trim(), "gone");
    r.set("files.env_strip", json!("HOME")).await;
    let o = r
        .call("shell", json!({ "command": "echo ${HOME:-gone}" }))
        .await;
    assert_eq!(o.text.trim(), "gone");
}

// FR-files-11
#[tokio::test]
async fn a_slow_command_moves_to_the_background_and_can_be_followed() {
    let r = rig("sh-bg").await;
    let o = r
        .call(
            "shell",
            json!({ "command": "echo first; while [ ! -e go ]; do sleep 0.05; done; echo done", "timeout": 1 }),
        )
        .await;
    assert!(!o.is_error, "{}", o.text);
    assert!(o.text.contains(&words::moved_to_background(1, 1)) && o.text.contains("first"));
    let o = r.call("terminal", json!({ "id": 1 })).await;
    assert!(o.text.contains("first") && o.text.contains(&words::still_running(1)));
    // the command goes on until this file is there
    r.write("go", "");
    let mut o = r.call("terminal", json!({ "id": 1 })).await;
    for _ in 0..400 {
        if !o.text.contains(&words::still_running(1)) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
        o = r.call("terminal", json!({ "id": 1 })).await;
    }
    assert!(
        o.text.contains("done") && o.text.contains(&words::finished_with(1, 0)),
        "{}",
        o.text
    );
    let l = r.call("terminal", json!({ "action": "list" })).await;
    assert!(l.text.contains("#1") && l.text.contains("echo first"));
    assert_eq!(
        r.call("terminal", json!({ "id": 9 })).await.text,
        words::no_job(9)
    );
}

// FR-files-12, FR-bot-10
#[tokio::test]
async fn at_most_eight_background_commands_per_bot() {
    let r = rig("sh-limit").await;
    let one = || r.call("shell", json!({ "command": "sleep 30", "timeout": 1 }));
    // together they take one second, not eight
    let all = tokio::join!(one(), one(), one(), one(), one(), one(), one(), one());
    for o in [all.0, all.1, all.2, all.3, all.4, all.5, all.6, all.7] {
        assert!(
            o.text.contains(&words::moved_to_background(1, 1)[..6]),
            "{}",
            o.text
        );
    }
    let started = Instant::now();
    let o = r
        .call("shell", json!({ "command": "sleep 30", "timeout": 1 }))
        .await;
    assert!(
        o.is_error && o.text.contains(&words::background_full(8)),
        "{}",
        o.text
    );
    assert!(started.elapsed() < Duration::from_secs(4));
    // the ninth was ended, the eight are still running
    assert_eq!(r.files.stop_all_background(r.bot), 8);
}

// FR-files-4, NFR-files-4
#[tokio::test]
async fn stop_ends_the_command_and_everything_it_started() {
    let r = rig("sh-stop").await;
    let ctx = r.ctx();
    let tool = r
        .files
        .tools()
        .into_iter()
        .find(|t| t.name() == "shell")
        .unwrap();
    let run = tokio::spawn(async move {
        tool.run(json!({ "command": TREE, "timeout": 100 }), ctx)
            .await
    });
    let p = pids(&r, "pids").await;
    assert!(p.iter().all(|x| alive(*x)));
    let t = Instant::now();
    r.stop.send_replace(true);
    let o = run.await.unwrap();
    assert_eq!(o.text, words::STOPPED);
    assert!(gone(&p).await, "left over: {p:?}");
    assert!(t.elapsed() < Duration::from_secs(2));
}

// NFR-files-4
#[tokio::test]
async fn dropping_the_call_ends_the_process_group_too() {
    let r = rig("sh-drop").await;
    let tool = r
        .files
        .tools()
        .into_iter()
        .find(|t| t.name() == "shell")
        .unwrap();
    let fut = tool.run(json!({ "command": TREE, "timeout": 100 }), r.ctx());
    let _ = tokio::time::timeout(Duration::from_millis(1500), fut).await;
    let p = pids(&r, "pids").await;
    assert!(gone(&p).await, "left over: {p:?}");
}

#[tokio::test]
async fn stopping_a_background_command_kills_its_group() {
    let r = rig("sh-bg-stop").await;
    let o = r
        .call("shell", json!({ "command": TREE, "timeout": 1 }))
        .await;
    assert!(o.text.contains("#1"), "{}", o.text);
    let p = pids(&r, "pids").await;
    let o = r
        .call("terminal", json!({ "id": 1, "action": "stop" }))
        .await;
    assert!(o.text.contains(&words::stopped_job(1)));
    assert!(gone(&p).await);
    assert_eq!(
        r.call("terminal", json!({ "id": 1 })).await.text,
        words::no_job(1)
    );
}

// FR-files-15
#[tokio::test]
async fn the_virtual_terminal_takes_typing_and_keys() {
    let r = rig("pty").await;
    let o = r
        .call("shell", json!({ "command": "printf 'name? '; read x; echo got:$x; read y; echo second:$y", "interactive": true }))
        .await;
    assert!(!o.is_error, "{}", o.text);
    assert!(
        o.text.contains(&words::terminal_opened(1)) && o.text.contains("name?"),
        "{}",
        o.text
    );
    let o = r
        .call(
            "terminal",
            json!({ "id": 1, "action": "type", "text": "bob\n" }),
        )
        .await;
    assert!(o.text.contains("got:bob"), "{}", o.text);
    r.call(
        "terminal",
        json!({ "id": 1, "action": "type", "text": "zed" }),
    )
    .await;
    let o = r
        .call(
            "terminal",
            json!({ "id": 1, "action": "key", "key": "Enter" }),
        )
        .await;
    assert!(
        o.text.contains("second:zed") && o.text.contains(&words::finished_with(1, 0)),
        "{}",
        o.text
    );
    assert!(
        r.call(
            "terminal",
            json!({ "id": 1, "action": "key", "key": "Hyper" })
        )
        .await
        .is_error
    );
}

// FR-files-16
#[tokio::test]
async fn ctrl_c_and_stop_end_a_terminal() {
    let r = rig("pty-keys").await;
    r.call(
        "shell",
        json!({ "command": "echo ready; sleep 300", "interactive": true }),
    )
    .await;
    let o = r
        .call(
            "terminal",
            json!({ "id": 1, "action": "key", "key": "Ctrl-C", "wait": 2 }),
        )
        .await;
    assert!(
        o.text.contains(&words::finished_with(1, 130)) || o.text.contains("#1 "),
        "{}",
        o.text
    );
    r.call(
        "shell",
        json!({ "command": "sleep 300", "interactive": true }),
    )
    .await;
    let o = r
        .call("terminal", json!({ "id": 2, "action": "stop" }))
        .await;
    assert!(o.text.contains(&words::stopped_job(2)));
    // typing into a plain background command is refused
    r.call("shell", json!({ "command": "sleep 5", "timeout": 1 }))
        .await;
    let o = r
        .call(
            "terminal",
            json!({ "id": 3, "action": "type", "text": "x" }),
        )
        .await;
    assert_eq!(o.text, words::not_terminal(3));
    r.files.stop_all_background(r.bot);
}

#[tokio::test]
async fn long_command_output_is_cut_and_the_whole_is_kept() {
    let r = rig("sh-long").await;
    let o = r.call("shell", json!({ "command": "seq 1 10000" })).await;
    assert!(o.text.chars().count() <= 20_300 && o.text.contains("read_result"));
    assert!(o.text.starts_with("1\n2\n") && o.text.trim_end().ends_with("10000"));
}

struct Blocking;

impl Sandbox for Blocking {
    fn wrap(&self, _c: &SandboxCall<'_>, argv: Vec<String>) -> Vec<String> {
        let mut v = vec!["/usr/bin/env".to_owned(), "FROM_SANDBOX=yes".to_owned()];
        v.extend(argv);
        v
    }
    fn blame(&self, _c: &SandboxCall<'_>) -> Option<String> {
        Some("rule-x".to_owned())
    }
}

#[tokio::test]
async fn the_sandbox_wraps_commands_and_is_named_when_it_denies() {
    let r = rig_with("sh-sandbox", Some(Arc::new(Blocking))).await;
    let o = r
        .call("shell", json!({ "command": "echo $FROM_SANDBOX" }))
        .await;
    assert_eq!(o.text.trim(), "yes");
    let o = r
        .call(
            "shell",
            json!({ "command": "echo 'x: Permission denied' >&2; exit 1" }),
        )
        .await;
    assert!(
        o.text.ends_with(&words::sandbox_denied("rule-x")),
        "{}",
        o.text
    );
    // no sandbox, no such line
    let plain = rig("sh-nosandbox").await;
    let o = plain
        .call(
            "shell",
            json!({ "command": "echo 'x: Permission denied' >&2" }),
        )
        .await;
    assert!(!o.text.contains(&words::sandbox_denied("")[..6]));
}

// FR-files-7
#[tokio::test]
async fn progress_lines_reach_the_thread_while_the_command_runs() {
    let r = rig("sh-live").await;
    let o = r
        .call("shell", json!({ "command": "echo one; sleep 1; echo two" }))
        .await;
    assert!(o.text.contains("two"));
    let events = r.db.thread_history(r.thread).await.unwrap();
    let live: Vec<String> = events
        .iter()
        .filter(|e| e.data.kind == "tool.progress")
        .map(|e| e.data.body.clone())
        .collect();
    assert!(!live.is_empty() && live[0].contains("one"), "{live:?}");
}

// NFR-files-5
#[tokio::test]
async fn background_commands_end_with_anybot() {
    let r = rig("sh-exit").await;
    let o = r
        .call(
            "shell",
            json!({ "command": "echo $$ > pid; exec sleep 300", "timeout": 1 }),
        )
        .await;
    assert!(o.text.contains("#1"));
    let pid: i32 = std::fs::read_to_string(r.path("pid"))
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    assert!(alive(pid));
    let Rig { files, .. } = r;
    drop(files);
    assert!(gone(&[pid]).await);
}

#[tokio::test]
#[ignore = "perf: run with --ignored"]
async fn perf_spawning_true_costs_little() {
    let r = rig("sh-perf").await;
    let n = 1000;
    let t = Instant::now();
    for _ in 0..n {
        let o = r.call("shell", json!({ "command": "true" })).await;
        assert!(!o.is_error);
    }
    let each = t.elapsed() / n;
    eprintln!("shell true: {each:?} each over {n} runs");
    assert!(each < Duration::from_millis(20), "{each:?}");
}

// NFR-files-3
#[tokio::test]
#[ignore = "perf: run with --ignored"]
async fn perf_search_a_hundred_thousand_files() {
    let r = rig("search-perf").await;
    for d in 0..100 {
        let dir = r.path(&format!("d{d}"));
        std::fs::create_dir_all(&dir).unwrap();
        for f in 0..1000 {
            std::fs::write(
                dir.join(format!("f{f}.txt")),
                format!("line {d} {f}\nsome text\n"),
            )
            .unwrap();
        }
    }
    r.write("d50/f500.txt", "the needle\n");
    let t = Instant::now();
    let o = r.call("search", json!({ "pattern": "needle" })).await;
    let took = t.elapsed();
    eprintln!("search 100k files: {took:?}");
    assert!(o.text.contains("d50/f500.txt:1:the needle"));
    assert!(took < Duration::from_secs(2), "{took:?}");
}
