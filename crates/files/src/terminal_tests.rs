//! Tests of `terminal`: key names, listing, typing into a virtual terminal, stopping, and the settle wait.

use std::time::Duration;

use serde_json::{Value, json};

use super::{key_bytes, settle};
use crate::tests::rig::{Rig, rig};
use crate::words;

async fn term(r: &Rig, args: Value) -> anybot_tools::ToolOutput {
    r.call("terminal", args).await
}

async fn open(r: &Rig, command: &str) {
    let o = r
        .call("shell", json!({"command": command, "interactive": true}))
        .await;
    assert!(o.text.starts_with(&words::terminal_opened(1)), "{}", o.text);
}

#[test]
fn named_keys_are_the_bytes_a_terminal_expects() {
    for (name, bytes) in [
        ("Enter", &b"\r"[..]),
        ("return", b"\r"),
        ("TAB", b"\t"),
        ("esc", b"\x1b"),
        ("Escape", b"\x1b"),
        ("space", b" "),
        ("Backspace", b"\x7f"),
        ("del", b"\x1b[3~"),
        ("Up", b"\x1b[A"),
        ("down", b"\x1b[B"),
        ("Right", b"\x1b[C"),
        ("left", b"\x1b[D"),
        ("Home", b"\x1b[H"),
        ("End", b"\x1b[F"),
        ("PageUp", b"\x1b[5~"),
        ("pagedown", b"\x1b[6~"),
    ] {
        assert_eq!(key_bytes(name).as_deref(), Some(bytes), "{name}");
    }
}

#[test]
fn a_control_letter_is_its_control_code() {
    assert_eq!(key_bytes("Ctrl-C"), Some(vec![3]));
    assert_eq!(key_bytes("ctrl+d"), Some(vec![4]));
    assert_eq!(key_bytes(" ctrl-a "), Some(vec![1]));
    assert_eq!(key_bytes("ctrl-z"), Some(vec![26]));
}

#[test]
fn unknown_keys_and_odd_control_names_are_not_keys() {
    for bad in ["", "f13", "ctrl-", "ctrl-ab", "ctrl-1", "ctrl-é", "shift"] {
        assert_eq!(key_bytes(bad), None, "{bad:?}");
    }
}

#[tokio::test]
async fn listing_with_nothing_running_says_so() {
    let r = rig("term-nolist").await;
    let o = term(&r, json!({"action": "list"})).await;
    assert_eq!(o.text, words::no_jobs());
}

#[tokio::test]
async fn an_unknown_action_is_refused_before_anything_else() {
    let r = rig("term-action").await;
    // the schema's enum stops it first when called as a tool; the function itself checks too
    let o = super::terminal(
        r.files.clone(),
        json!({"action": "dance", "id": 1}),
        r.ctx(),
    )
    .await;
    assert!(o.is_error);
    assert_eq!(o.text, words::bad_action("dance"));
}

#[tokio::test]
async fn an_id_is_needed_and_must_be_known() {
    let r = rig("term-id").await;
    let o = term(&r, json!({"action": "screen"})).await;
    assert!(
        o.is_error && o.text.starts_with(&words::need("id")),
        "{}",
        o.text
    );
    let o = term(&r, json!({"action": "screen", "id": 9})).await;
    assert!(
        o.is_error && o.text.starts_with(&words::no_job(9)),
        "{}",
        o.text
    );
    let o = term(&r, json!({"id": -1})).await;
    assert!(
        o.is_error && o.text.starts_with(&words::need("id")),
        "a negative id is no id"
    );
}

#[tokio::test]
async fn a_terminal_takes_typing_and_shows_the_result_on_its_screen() {
    let r = rig("term-type").await;
    open(&r, "read x; echo got-$x; sleep 30").await;
    let o = term(&r, json!({"id": 1, "action": "type", "text": "abc\n"})).await;
    assert!(!o.is_error, "{}", o.text);
    assert!(
        o.text.contains("got-abc") && o.text.ends_with(&words::still_running(1)),
        "{}",
        o.text
    );
    r.files.jobs.stop_all(r.bot);
}

// FR-files-16
#[tokio::test]
async fn a_key_press_reaches_the_terminal() {
    let r = rig("term-key").await;
    open(&r, "read x; echo ended-$?").await;
    let o = term(
        &r,
        json!({"id": 1, "action": "key", "key": "Enter", "wait": 2}),
    )
    .await;
    assert!(o.text.contains("ended-0"), "{}", o.text);
    assert!(o.text.ends_with(&words::finished_with(1, 0)), "{}", o.text);
}

#[tokio::test]
async fn a_key_that_does_not_exist_is_an_error() {
    let r = rig("term-badkey").await;
    open(&r, "cat").await;
    let o = term(&r, json!({"id": 1, "action": "key", "key": "hyper-x"})).await;
    assert!(o.is_error);
    assert_eq!(o.text, words::bad_key("hyper-x"));
    r.files.jobs.stop_all(r.bot);
}

#[tokio::test]
async fn typing_into_a_plain_background_command_is_refused() {
    let r = rig("term-notpty").await;
    let o = r
        .call("shell", json!({"command": "sleep 30", "timeout": 1}))
        .await;
    assert!(o.text.starts_with(&words::moved_to_background(1, 1)));
    for args in [
        json!({"id": 1, "action": "type", "text": "x"}),
        json!({"id": 1, "action": "key", "key": "Enter"}),
    ] {
        let o = term(&r, args).await;
        assert!(o.is_error);
        assert_eq!(o.text, words::not_terminal(1));
    }
    r.files.jobs.stop_all(r.bot);
}

#[tokio::test]
async fn the_list_shows_running_and_finished_commands_with_their_numbers() {
    let r = rig("term-list").await;
    r.call("shell", json!({"command": "sleep 30", "timeout": 1}))
        .await;
    r.call(
        "shell",
        json!({"command": "sleep 0.3; echo x", "timeout": 1}),
    )
    .await;
    // the second one ends within its timeout and never reaches the list
    let o = term(&r, json!({"action": "list"})).await;
    assert_eq!(o.text, words::job_line(1, words::STATE_RUNNING, "sleep 30"));
    r.files.jobs.stop_all(r.bot);
}

#[tokio::test]
async fn stopping_ends_the_command_names_the_bot_as_the_stopper_and_forgets_it() {
    let r = rig("term-stop").await;
    r.call(
        "shell",
        json!({"command": "echo going; sleep 30", "timeout": 1}),
    )
    .await;
    let job = r.files.jobs.get(r.bot, 1).unwrap();
    let o = term(&r, json!({"id": 1, "action": "stop"})).await;
    assert!(!o.is_error);
    assert!(
        o.text.starts_with(&words::stopped_job(1)) && o.text.contains("going"),
        "{}",
        o.text
    );
    assert_eq!(job.stopped_by(), Some("bot"));
    assert!(job.exit_code().is_some());
    assert!(r.files.jobs.get(r.bot, 1).is_none());
}

#[tokio::test]
async fn the_screen_action_only_looks() {
    let r = rig("term-screen").await;
    open(&r, "echo ready; sleep 30").await;
    let o = term(&r, json!({"id": 1})).await;
    assert!(
        o.text.contains("ready") && o.text.ends_with(&words::still_running(1)),
        "{}",
        o.text
    );
    r.files.jobs.stop_all(r.bot);
}

#[tokio::test]
async fn screen_with_explicit_wait_waits_for_completion_or_new_output() {
    let r = rig("term-screen-wait").await;
    let first = r
        .call(
            "shell",
            json!({"command": "echo start; sleep 1.6; echo finished-audio", "timeout": 1}),
        )
        .await;
    assert!(first.text.starts_with(&words::moved_to_background(1, 1)));
    let o = term(&r, json!({"id": 1, "action": "screen", "wait": 5})).await;
    assert!(!o.is_error, "{}", o.text);
    assert!(
        o.text.contains("finished-audio") && o.text.ends_with(&words::finished_with(1, 0)),
        "{}",
        o.text
    );
}

// FR-files-16
#[tokio::test]
async fn settling_returns_early_once_the_screen_is_quiet_and_at_once_when_the_command_ended() {
    let r = rig("term-settle").await;
    open(&r, "echo hi; sleep 30").await;
    let job = r.files.jobs.get(r.bot, 1).unwrap();
    let mut ctx = r.ctx();
    let t = std::time::Instant::now();
    assert!(!settle(&job, &mut ctx, Duration::from_secs(20)).await);
    assert!(
        t.elapsed() < Duration::from_secs(10),
        "a quiet screen settles early"
    );
    job.kill();
    assert!(job.wait_end(Duration::from_secs(5)).await);
    let t = std::time::Instant::now();
    assert!(!settle(&job, &mut ctx, Duration::from_secs(20)).await);
    assert!(
        t.elapsed() < Duration::from_secs(1),
        "an ended command settles at once"
    );
}

#[tokio::test]
async fn settling_says_true_when_the_user_pressed_stop() {
    let r = rig("term-cancel").await;
    open(&r, "while true; do echo tick; sleep 0.05; done").await;
    let job = r.files.jobs.get(r.bot, 1).unwrap();
    let mut ctx = r.ctx();
    r.stop.send_replace(true);
    assert!(settle(&job, &mut ctx, Duration::from_secs(20)).await);
    job.kill();
}
