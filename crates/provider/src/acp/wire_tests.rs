//! Tests of the child process and its JSON-RPC lines, with plain shell programs as the child.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Value, json};

/// Whether a process is still there (a zombie waiting for its parent is gone).
fn alive(pid: u32) -> bool {
    std::process::Command::new("ps")
        .args(["-o", "stat=", "-p", &pid.to_string()])
        .output()
        .is_ok_and(|o| {
            let state = String::from_utf8_lossy(&o.stdout);
            !state.trim().is_empty() && !state.trim().starts_with('Z')
        })
}

use super::{Incoming, Peer, RpcError, STDERR_KEEP, SpawnError, keep_tail, parse};

fn dir(name: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/tmp/provider-wire")
        .join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

/// A shell script saved in `d`, as a start command line.
fn sh(d: &Path, script: &str) -> String {
    std::fs::create_dir_all(d).unwrap();
    let file = d.join("agent.sh");
    std::fs::write(&file, script).unwrap();
    format!("/bin/sh {}", file.display())
}

async fn next(p: &mut Peer) -> Incoming {
    tokio::time::timeout(Duration::from_secs(10), p.recv())
        .await
        .expect("no message in time")
}

#[test]
fn a_line_with_a_method_and_an_id_is_a_request() {
    let Some(Incoming::Request { id, method, params }) =
        parse(r#"{"jsonrpc":"2.0","id":"a1","method":"fs/read","params":{"p":1}}"#)
    else {
        panic!("not a request");
    };
    assert_eq!(
        (id, method.as_str(), params),
        (json!("a1"), "fs/read", json!({"p": 1}))
    );
}

#[test]
fn a_line_with_a_method_and_no_id_or_a_null_id_is_a_notification() {
    for line in [
        r#"{"method":"session/update","params":{"x":1}}"#,
        r#"{"id":null,"method":"session/update","params":{"x":1}}"#,
    ] {
        let Some(Incoming::Notification { method, params }) = parse(line) else {
            panic!("{line}");
        };
        assert_eq!(
            (method.as_str(), params),
            ("session/update", json!({"x": 1}))
        );
    }
    let Some(Incoming::Notification { params, .. }) = parse(r#"{"method":"ping"}"#) else {
        panic!();
    };
    assert_eq!(params, Value::Null);
}

#[test]
fn a_line_with_an_id_and_a_result_is_a_response() {
    let Some(Incoming::Response { id, result }) = parse(r#"{"id":4,"result":{"ok":true}}"#) else {
        panic!();
    };
    assert_eq!((id, result), (4, Ok(json!({"ok": true}))));
    let Some(Incoming::Response { result, .. }) = parse(r#"{"id":4}"#) else {
        panic!();
    };
    assert_eq!(result, Ok(Value::Null), "no result is null");
}

#[test]
fn an_error_reply_keeps_its_code_and_message() {
    let Some(Incoming::Response { result, .. }) =
        parse(r#"{"id":5,"error":{"code":-32000,"message":"login"}}"#)
    else {
        panic!();
    };
    assert_eq!(
        result,
        Err(RpcError {
            code: -32000,
            message: "login".into()
        })
    );
    let Some(Incoming::Response { result, .. }) = parse(r#"{"id":5,"error":{}}"#) else {
        panic!();
    };
    assert_eq!(
        result,
        Err(RpcError {
            code: 0,
            message: String::new()
        })
    );
}

#[test]
fn lines_that_are_not_messages_are_dropped() {
    for line in [
        "",
        "not json",
        "[1,2]",
        r#"{"jsonrpc":"2.0"}"#,
        r#"{"id":"text-id","result":1}"#,
    ] {
        assert!(parse(line).is_none(), "{line:?}");
    }
}

#[test]
fn only_the_end_of_stderr_is_kept() {
    let mut buf = Vec::new();
    keep_tail(&mut buf, b"abc");
    keep_tail(&mut buf, b"def");
    assert_eq!(buf, b"abcdef");
    let big = vec![b'x'; STDERR_KEEP + 10];
    keep_tail(&mut buf, &big);
    assert_eq!(buf.len(), STDERR_KEEP);
    keep_tail(&mut buf, b"END");
    assert!(buf.ends_with(b"xxEND") && buf.len() == STDERR_KEEP);
}

#[tokio::test]
async fn a_blank_command_or_a_missing_program_is_missing() {
    let d = dir("missing");
    assert!(matches!(
        Peer::spawn("   ", &d, &[]).await,
        Err(SpawnError::Missing)
    ));
    assert!(matches!(
        Peer::spawn("/no/such/agent --acp", &d, &[]).await,
        Err(SpawnError::Missing)
    ));
}

#[tokio::test]
async fn a_work_folder_that_cannot_be_made_is_an_error_in_words() {
    let d = dir("blocked");
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("file"), "x").unwrap();
    let Err(SpawnError::Other(text)) = Peer::spawn("/bin/true", &d.join("file/sub"), &[]).await
    else {
        panic!("not an error");
    };
    assert!(
        anybot_core::flat(&text).starts_with("agent_workdir(why="),
        "{text}"
    );
}

#[tokio::test]
async fn the_program_runs_in_the_work_folder_which_is_made_when_missing() {
    let d = dir("cwd");
    let work = d.join("deep/work");
    let cmd = sh(
        &d,
        "pwd > where.txt\nprintf '%s\\n' '{\"method\":\"hello\"}'\n",
    );
    let mut p = Peer::spawn(&cmd, &work, &[]).await.unwrap();
    assert!(
        matches!(next(&mut p).await, Incoming::Notification { method, .. } if method == "hello")
    );
    let wrote = std::fs::read_to_string(work.join("where.txt")).unwrap();
    assert!(wrote.trim().ends_with("deep/work"), "{wrote}");
}

#[tokio::test]
async fn what_we_send_arrives_as_json_rpc_lines() {
    let d = dir("send");
    // the child hands every line back, so each message is read as the agent would read it
    let mut p = Peer::spawn("/bin/cat", &d, &[]).await.unwrap();
    let a = p.request("initialize", json!({"v": 1})).await.unwrap();
    let b = p.request("session/new", json!({})).await.unwrap();
    assert_eq!((a, b), (1, 2), "ids count up from one");
    let Incoming::Request { id, method, params } = next(&mut p).await else {
        panic!("not a request");
    };
    assert_eq!(
        (id, method.as_str(), params),
        (json!(1), "initialize", json!({"v": 1}))
    );
    assert!(matches!(next(&mut p).await, Incoming::Request { id, .. } if id == json!(2)));
    p.notify("session/cancel", json!({"s": "1"})).await.unwrap();
    assert!(
        matches!(next(&mut p).await, Incoming::Notification { method, .. } if method == "session/cancel")
    );
    p.reply(json!(9), json!({"done": 1})).await.unwrap();
    assert!(
        matches!(next(&mut p).await, Incoming::Response { id: 9, result: Ok(v) } if v == json!({"done": 1}))
    );
    p.reply_error(json!(10), -32601, "no").await.unwrap();
    let Incoming::Response { id, result } = next(&mut p).await else {
        panic!("not a response");
    };
    assert_eq!(
        (id, result),
        (
            10,
            Err(RpcError {
                code: -32601,
                message: "no".into()
            })
        )
    );
    p.kill().await;
}

#[tokio::test]
async fn when_the_program_ends_closed_comes_with_the_end_of_its_stderr() {
    let d = dir("stderr");
    let cmd = sh(&d, "echo 'first line' >&2\necho 'the reason' >&2\nexit 3\n");
    let mut p = Peer::spawn(&cmd, &d, &[]).await.unwrap();
    assert!(matches!(next(&mut p).await, Incoming::Closed));
    assert_eq!(p.stderr_tail(), "first line\nthe reason");
    assert!(
        matches!(next(&mut p).await, Incoming::Closed),
        "and keeps saying so"
    );
    for _ in 0..200 {
        if !p.alive() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("the program is still counted as alive");
}

#[tokio::test]
async fn lines_that_are_not_messages_do_not_stop_the_flow() {
    let d = dir("noise");
    let cmd = sh(&d, "echo 'starting up...'\necho '{\"method\":\"real\"}'\n");
    let mut p = Peer::spawn(&cmd, &d, &[]).await.unwrap();
    assert!(
        matches!(next(&mut p).await, Incoming::Notification { method, .. } if method == "real")
    );
}

#[tokio::test]
async fn killing_ends_the_program_and_what_it_started() {
    let d = dir("kill");
    let cmd = sh(&d, "sleep 300 &\necho $! > child.pid\nwait\n");
    let mut p = Peer::spawn(&cmd, &d, &[]).await.unwrap();
    let pid_file = d.join("child.pid");
    for _ in 0..200 {
        if pid_file.exists()
            && !std::fs::read_to_string(&pid_file)
                .unwrap()
                .trim()
                .is_empty()
        {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    let child: u32 = std::fs::read_to_string(&pid_file)
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    assert!(p.alive());
    p.kill().await;
    assert!(!p.alive());
    for _ in 0..200 {
        if !alive(child) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("the grandchild is still alive");
}

#[tokio::test]
async fn dropping_a_running_peer_ends_its_program() {
    let d = dir("drop");
    let cmd = sh(&d, "echo $$ > prog.pid\nsleep 300\n");
    let p = Peer::spawn(&cmd, &d, &[]).await.unwrap();
    let pid_file = d.join("prog.pid");
    for _ in 0..200 {
        if std::fs::read_to_string(&pid_file).is_ok_and(|t| !t.trim().is_empty()) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    let pid: u32 = std::fs::read_to_string(&pid_file)
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    drop(p);
    for _ in 0..200 {
        if !alive(pid) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("the program is still alive");
}

#[tokio::test]
async fn extra_variables_reach_the_child_on_top_of_the_inherited_ones() {
    let d = dir("extra-env");
    let cmd = sh(
        &d,
        "printf '%s|%s' \"$AB_EXTRA\" \"$PATH\" > seen.txt\nprintf '%s\\n' '{\"method\":\"hello\"}'\n",
    );
    let mut p = Peer::spawn(&cmd, &d, &[("AB_EXTRA", "128000".to_string())])
        .await
        .unwrap();
    next(&mut p).await;
    let seen = std::fs::read_to_string(d.join("seen.txt")).unwrap();
    let (extra, path) = seen.split_once('|').unwrap();
    assert_eq!(extra, "128000");
    assert!(!path.is_empty());
}
