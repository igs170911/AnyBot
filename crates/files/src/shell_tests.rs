//! Tests of `shell`: refusals, timeouts and the background limit, secrets, sandbox wrapping, result text.

use std::sync::Arc;
use std::time::Instant;

use serde_json::{Value, json};
use tokio::sync::watch;

use super::{ended_text, tail_chars};
use crate::jobs::{Job, MAX_BACKGROUND, OutBuf, Screen};
use crate::tests::rig::{Rig, rig, rig_with};
use crate::{Sandbox, SandboxCall, words};

async fn sh(r: &Rig, args: Value) -> anybot_tools::ToolOutput {
    r.call("shell", args).await
}

/// A background job that never ends and has no process.
fn parked(r: &Rig, id: u32) -> watch::Sender<Option<i32>> {
    let (tx, rx) = watch::channel(None);
    let job = Arc::new(Job::new(
        id,
        r.bot,
        "parked".into(),
        Screen::Pipe(OutBuf::default()),
        0,
        rx,
    ));
    r.files.jobs.add(job.clone());
    r.files.jobs.move_to_background(&job);
    tx
}

struct Prefix;

impl Sandbox for Prefix {
    fn wrap(&self, _: &SandboxCall<'_>, argv: Vec<String>) -> Vec<String> {
        let mut v = vec!["/usr/bin/env".to_owned(), "WRAPPED=1".to_owned()];
        v.extend(argv);
        v
    }
    fn boxed(&self, _: &SandboxCall<'_>, argv: Vec<String>) -> Option<Vec<String>> {
        let mut v = vec!["/usr/bin/env".to_owned(), "WRAPPED=box".to_owned()];
        v.extend(argv);
        Some(v)
    }
    fn blame(&self, call: &SandboxCall<'_>) -> Option<String> {
        Some(format!("seen:{}", call.output.lines().count()))
    }
}

struct Broken;

impl Sandbox for Broken {
    fn wrap(&self, _: &SandboxCall<'_>, _: Vec<String>) -> Vec<String> {
        vec!["/definitely/not/a/program".to_owned()]
    }
}

#[test]
fn the_tail_is_counted_in_characters() {
    assert_eq!(tail_chars("hello", 10), "hello");
    assert_eq!(tail_chars("hello", 2), "lo");
    assert_eq!(tail_chars("字字字字", 2), "字字");
    assert_eq!(tail_chars("abc", 0), "");
}

#[tokio::test]
async fn a_command_that_ends_well_returns_its_output_and_leaves_no_job() {
    let r = rig("shell-ok").await;
    let o = sh(&r, json!({"command": "echo hi"})).await;
    assert_eq!((o.is_error, o.text.as_str()), (false, "hi\n"));
    assert!(r.files.jobs.list(r.bot).is_empty());
}

// FR-files-8
#[tokio::test]
async fn a_failing_command_is_an_error_that_leads_with_the_exit_code() {
    let r = rig("shell-fail").await;
    let o = sh(&r, json!({"command": "echo boom; exit 4"})).await;
    assert!(o.is_error);
    assert_eq!(o.text, format!("{}\nboom\n", words::exit_code(4)));
}

#[tokio::test]
async fn the_command_argument_is_required() {
    let r = rig("shell-need").await;
    let o = sh(&r, json!({})).await;
    assert!(o.is_error && o.text.contains("command"), "{}", o.text);
}

#[tokio::test]
async fn a_command_ending_in_an_ampersand_is_refused_and_not_run() {
    let r = rig("shell-amp").await;
    let o = sh(&r, json!({"command": "touch ran.txt &"})).await;
    assert!(o.is_error);
    assert_eq!(o.text, words::TRAILING_AMPERSAND);
    assert!(!r.path("ran.txt").exists());
}

// FR-files-11
#[tokio::test]
async fn a_command_that_takes_too_long_moves_to_the_background_with_a_number() {
    let r = rig("shell-bg").await;
    let o = sh(
        &r,
        json!({"command": "echo started; sleep 30", "timeout": 1}),
    )
    .await;
    assert!(!o.is_error, "{}", o.text);
    assert!(
        o.text.starts_with(&words::moved_to_background(1, 1)),
        "{}",
        o.text
    );
    assert!(o.text.contains("started"));
    assert_eq!(r.files.jobs.running_in_background(r.bot), 1);
    r.files.jobs.stop_all(r.bot);
}

// FR-files-12
#[tokio::test]
async fn when_the_background_is_full_a_slow_command_is_stopped_instead() {
    let r = rig("shell-full").await;
    let keep: Vec<_> = (100..100 + u32::try_from(MAX_BACKGROUND).unwrap())
        .map(|i| parked(&r, i))
        .collect();
    let t = Instant::now();
    let o = sh(
        &r,
        json!({"command": "echo partial; sleep 30", "timeout": 1}),
    )
    .await;
    assert!(o.is_error);
    assert!(
        o.text.contains("partial") && o.text.contains(&words::timed_out_full(1, MAX_BACKGROUND)),
        "{}",
        o.text
    );
    assert!(t.elapsed().as_secs() < 10, "the command was stopped");
    drop(keep);
}

#[tokio::test]
async fn the_timeout_is_kept_between_one_second_and_ten_minutes() {
    let r = rig("shell-clamp").await;
    let o = sh(&r, json!({"command": "sleep 30", "timeout": 0})).await;
    assert!(
        o.text.starts_with(&words::moved_to_background(1, 1)),
        "{}",
        o.text
    );
    r.files.jobs.stop_all(r.bot);
}

#[tokio::test]
async fn a_command_key_is_in_the_environment_and_its_value_is_masked_in_output() {
    use anybot_store::{Kind, NewSecret};
    let r = rig("shell-env").await;
    let s = NewSecret {
        kind: Kind::CommandKey,
        name: "deploy".into(),
        env_name: Some("DEPLOY_KEY".into()),
        hint: String::new(),
        bots: vec![r.bot],
        value: "s3cr3t-value-123".into(),
    };
    r.vault.add_secret(&r.db, s).await.unwrap();
    let o = sh(
        &r,
        json!({"command": "echo \"len=${#DEPLOY_KEY}\"; echo $DEPLOY_KEY", "env": ["deploy"]}),
    )
    .await;
    assert!(!o.is_error, "{}", o.text);
    assert!(
        o.text.contains("len=16"),
        "the command saw the real value: {}",
        o.text
    );
    assert!(!o.text.contains("s3cr3t-value-123"), "{}", o.text);
}

#[tokio::test]
async fn an_unknown_secret_placeholder_stops_the_command_before_it_runs() {
    let r = rig("shell-nosecret").await;
    let o = sh(
        &r,
        json!({"command": "touch ran.txt; echo {{secret:nope}}"}),
    )
    .await;
    assert!(
        o.is_error && o.text.starts_with("指令密鑰有問題"),
        "{}",
        o.text
    );
    assert!(!r.path("ran.txt").exists());
}

#[tokio::test]
async fn without_a_vault_placeholders_stay_as_written() {
    let r = rig("shell-novault").await;
    let files = crate::Files::without_secrets()
        .with_permit_check(Arc::new(anybot_tools::test_support::AcceptAll));
    let tool = files
        .tools()
        .into_iter()
        .find(|t| t.name() == "shell")
        .unwrap();
    let o = tool
        .run(json!({"command": "echo '{{secret:x}}'"}), r.ctx())
        .await;
    assert_eq!(o.text, "{{secret:x}}\n");
}

// FR-files-6
#[tokio::test]
async fn the_sandbox_wraps_the_command_and_a_denial_names_its_rule() {
    let r = rig_with("shell-wrap", Some(Arc::new(Prefix))).await;
    let o = sh(&r, json!({"command": "echo $WRAPPED"})).await;
    assert_eq!(o.text, "1\n");
    let o = sh(
        &r,
        json!({"command": "echo 'x: Permission denied' >&2; exit 1"}),
    )
    .await;
    assert!(
        o.text.ends_with(&words::sandbox_denied("seen:2")),
        "{}",
        o.text
    );
}

/// A permit that only holds in the box.
fn boxed(r: &Rig) -> anybot_tools::ToolContext {
    let mut ctx = r.ctx();
    ctx.permit = anybot_tools::Permit::boxed(String::new());
    ctx
}

// INV-box-3
#[tokio::test]
async fn a_call_let_through_for_the_box_runs_in_it_or_not_at_all() {
    let args = json!({ "command": "echo $WRAPPED; touch ran" });
    let r = rig_with("shell-boxed", Some(Arc::new(Prefix))).await;
    let o = r.tool("shell").run(args.clone(), boxed(&r)).await;
    assert_eq!(o.text, "box\n");
    // no box on this machine: nothing runs
    let r = rig("shell-boxed-none").await;
    let o = r.tool("shell").run(args, boxed(&r)).await;
    assert!(o.is_error && o.text == words::NO_BOX, "{}", o.text);
    assert!(!r.path("ran").exists());
}

#[tokio::test]
async fn a_command_the_box_stopped_says_how_to_ask_for_more() {
    let r = rig("shell-boxed-words").await;
    let ctx = boxed(&r);
    let said = "PermissionError: [Errno 1] Operation not permitted";
    let text = ended_text(&r.files, &ctx, &r.work, 1, said).await;
    assert!(text.ends_with(words::BOXED), "{text}");
    let own = ended_text(&r.files, &ctx, &r.work, 1, "assertion failed").await;
    assert!(!own.contains(words::BOXED), "{own}");
}

#[tokio::test]
async fn a_program_that_cannot_start_is_reported_and_leaves_no_job() {
    let r = rig_with("shell-spawnfail", Some(Arc::new(Broken))).await;
    let o = sh(&r, json!({"command": "echo hi"})).await;
    assert!(o.is_error && o.text.starts_with("沒辦法執行"), "{}", o.text);
    assert!(r.files.jobs.list(r.bot).is_empty());
}

// FR-files-8
#[tokio::test]
async fn ended_text_says_when_there_was_no_output() {
    let r = rig("shell-ended-empty").await;
    assert_eq!(
        ended_text(&r.files, &r.ctx(), &r.work, 0, "  \n").await,
        words::NO_OUTPUT
    );
}

#[tokio::test]
async fn ended_text_names_the_sandbox_only_for_a_permission_denial() {
    let r = rig_with("shell-ended-blame", Some(Arc::new(Prefix))).await;
    let ctx = r.ctx();
    let plain = ended_text(&r.files, &ctx, &r.work, 1, "no such file").await;
    assert_eq!(plain, format!("{}\nno such file", words::exit_code(1)));
    let denied = ended_text(&r.files, &ctx, &r.work, 0, "cat: x: Permission denied").await;
    assert!(
        denied.ends_with(&words::sandbox_denied("seen:1")),
        "{denied}"
    );
}

#[tokio::test]
async fn an_apple_event_refused_by_macos_says_which_switch_to_turn_on() {
    let r = rig("shell-ended-automation").await;
    let ctx = r.ctx();
    let said = "execution error: Not authorized to send Apple events to Notes. (-1743)";
    let text = ended_text(&r.files, &ctx, &r.work, 1, said).await;
    assert!(text.ends_with(words::AUTOMATION_DENIED), "{text}");
    let other = ended_text(&r.files, &ctx, &r.work, 1, "no such file").await;
    assert!(!other.contains("Automation"), "{other}");
}

#[tokio::test]
async fn a_program_that_wants_a_window_is_pointed_at_open_app() {
    let r = rig("shell-ended-window").await;
    let ctx = r.ctx();
    let said = "Gtk-WARNING **: cannot open display: ";
    let text = ended_text(&r.files, &ctx, &r.work, 1, said).await;
    assert!(text.ends_with(words::NO_WINDOW), "{text}");
    let gtk = "Gtk:ERROR:gtkwindow.c: assertion failed";
    let text = ended_text(&r.files, &ctx, &r.work, 134, gtk).await;
    assert!(text.contains("open_app"), "{text}");
    let other = ended_text(&r.files, &ctx, &r.work, 1, "no such file").await;
    assert!(!other.contains("open_app"), "{other}");
}

#[tokio::test]
async fn a_terminal_command_that_ends_at_once_returns_its_screen() {
    let r = rig("shell-pty-end").await;
    let o = sh(
        &r,
        json!({"command": "echo shown; exit 2", "interactive": true}),
    )
    .await;
    assert!(o.is_error);
    assert!(
        o.text.starts_with(&words::exit_code(2)) && o.text.contains("shown"),
        "{}",
        o.text
    );
}

#[tokio::test]
async fn a_terminal_that_waits_stays_open_in_the_background() {
    let r = rig("shell-pty-open").await;
    let o = sh(&r, json!({"command": "cat", "interactive": true})).await;
    assert!(!o.is_error, "{}", o.text);
    assert!(o.text.starts_with(&words::terminal_opened(1)), "{}", o.text);
    r.files.jobs.stop_all(r.bot);
}

#[tokio::test]
async fn when_the_background_is_full_a_waiting_terminal_is_closed() {
    let r = rig("shell-pty-full").await;
    let keep: Vec<_> = (100..100 + u32::try_from(MAX_BACKGROUND).unwrap())
        .map(|i| parked(&r, i))
        .collect();
    let o = sh(&r, json!({"command": "cat", "interactive": true})).await;
    assert!(o.is_error);
    assert_eq!(o.text, words::background_full(MAX_BACKGROUND));
    drop(keep);
}
