//! The external-agent client against a fake agent program.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anybot_provider::{
    Acp, AcpPool, AgentSpec, DoneReason, ErrorKind, Event, Failure, Message, Request, Role,
    Timeouts,
};
use tokio::sync::mpsc::Receiver;

const FAKE: &str = env!("CARGO_BIN_EXE_fake_acp_agent");

fn spec(words: &str) -> AgentSpec {
    AgentSpec {
        key: format!("t-{words}"),
        name: "測試 Agent".into(),
        command: format!("{FAKE} {words}"),
        login: "fake login".into(),
        kind: "fake".into(),
    }
}

fn dir(name: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("acp")
        .join(name);
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn client(name: &str, words: &str, pool: &AcpPool) -> Acp {
    let t = Timeouts {
        connect: Duration::from_secs(5),
        first_token: Duration::from_secs(10),
        idle: Duration::from_secs(10),
    };
    Acp::new(spec(words), dir(name), pool.clone(), t)
}

fn ask(session: Option<&str>, messages: Vec<Message>) -> Request {
    let mut r = Request::ask("default", "");
    r.messages = messages;
    r.session = session.map(str::to_owned);
    r
}

fn user(text: &str) -> Vec<Message> {
    vec![Message::text(Role::User, text)]
}

async fn collect(mut rx: Receiver<Event>) -> Vec<Event> {
    let mut out = Vec::new();
    while let Some(e) = rx.recv().await {
        out.push(e);
    }
    out
}

fn text_of(events: &[Event]) -> String {
    events
        .iter()
        .filter_map(|e| match e {
            Event::TextDelta { text } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

/// The value after `key=` up to the next `;`.
fn field(text: &str, key: &str) -> String {
    let start = text
        .find(&format!("{key}="))
        .map_or(0, |i| i + key.len() + 1);
    text[start..]
        .split(';')
        .next()
        .unwrap_or_default()
        .to_owned()
}

fn alive(pid: &str) -> bool {
    std::process::Command::new("ps")
        .args(["-o", "stat=", "-p", pid])
        .output()
        .is_ok_and(|o| {
            let state = String::from_utf8_lossy(&o.stdout);
            !state.trim().is_empty() && !state.trim().starts_with('Z')
        })
}

async fn until(limit: Duration, mut done: impl FnMut() -> bool) -> bool {
    let end = Instant::now() + limit;
    while Instant::now() < end {
        if done() {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    done()
}

/// A data folder given as a relative path (`--data target/dev-data`) must
/// still reach the agent as an absolute working folder.
#[tokio::test]
async fn relative_folder_reaches_the_agent_as_an_absolute_path() {
    let rel = PathBuf::from("../../target/tmp/acp-relative");
    let _ = std::fs::remove_dir_all(&rel);
    let a = Acp::new(spec(""), rel, AcpPool::default(), Timeouts::default());
    let probe = a.check("ok").await.unwrap();
    assert_eq!(probe.agent, "Fake Agent 1.0");
}

#[tokio::test]
async fn missing_command_is_reported_as_missing() {
    let pool = AcpPool::default();
    let mut s = spec("");
    s.command = "no-such-agent-program --acp".into();
    let a = Acp::new(s, dir("missing"), pool.clone(), Timeouts::default());
    assert_eq!(a.probe().await.unwrap_err(), Failure::Missing);
    let events = collect(a.chat(&ask(None, user("hi")))).await;
    let Some(Event::Error { kind, message }) = events.last() else {
        panic!("{events:?}");
    };
    assert_eq!(*kind, ErrorKind::Unreachable);
    assert_eq!(
        anybot_core::flat(message),
        "agent_missing(program=no-such-agent-program)"
    );
}

#[test]
fn a_missing_npx_says_it_is_node_js_that_is_missing() {
    let mut s = spec("");
    s.command = "npx -y @agentclientprotocol/codex-acp@1.0.0".into();
    assert_eq!(
        anybot_core::flat(&s.error(Failure::Missing).message),
        "agent_missing(program=npx (Node.js))"
    );
}

#[tokio::test]
async fn login_needed_names_the_login_command() {
    let pool = AcpPool::default();
    let a = client("login", "login", &pool);
    assert_eq!(a.probe().await.unwrap_err(), Failure::Login);
    let events = collect(a.chat(&ask(None, user("hi")))).await;
    let Some(Event::Error { kind, message }) = events.last() else {
        panic!("{events:?}");
    };
    assert_eq!(*kind, ErrorKind::AuthInvalid);
    assert!(message.contains("fake login"), "{message}");
}

#[tokio::test]
async fn answer_arrives_in_three_pieces_then_done() {
    let pool = AcpPool::default();
    let a = client("normal", "", &pool);
    let events = collect(a.chat(&ask(None, user("hi")))).await;
    assert_eq!(
        events,
        vec![
            Event::ThinkingDelta {
                text: "想一想".into()
            },
            Event::TextDelta { text: "one".into() },
            Event::TextDelta {
                text: " two".into()
            },
            Event::TextDelta {
                text: " three".into()
            },
            Event::Done {
                reason: DoneReason::Stop
            },
        ]
    );
    assert!(pool.is_empty(), "one-shot chats keep nothing");
    let probe = a.probe().await.unwrap();
    assert_eq!(probe.agent, "Fake Agent 1.0");
}

// FR-prov-16
#[tokio::test]
async fn second_turn_reuses_the_program_and_session() {
    let pool = AcpPool::default();
    let a = client("reuse", "echo", &pool);
    let one = text_of(&collect(a.chat(&ask(Some("7"), user("第一句")))).await);
    let two = text_of(&collect(a.chat(&ask(Some("7"), user("第二句")))).await);
    assert_eq!(field(&one, "pid"), field(&two, "pid"));
    assert_eq!(field(&one, "session"), field(&two, "session"));
    assert_eq!(pool.len(), 1);
    let other = text_of(&collect(a.chat(&ask(Some("8"), user("別段")))).await);
    assert_ne!(field(&one, "pid"), field(&other, "pid"));
    pool.close_all().await;
    assert!(until(Duration::from_secs(2), || !alive(&field(&one, "pid"))).await);
}

#[tokio::test]
async fn only_the_first_prompt_carries_instructions_and_earlier_talk() {
    let pool = AcpPool::default();
    let a = client("prompts", "echo", &pool);
    let first = vec![
        Message::text(Role::System, "你是小幫手"),
        Message::text(Role::User, "舊問題"),
        Message::text(Role::Assistant, "舊答案"),
        Message::text(Role::User, "第一句"),
    ];
    let one = text_of(&collect(a.chat(&ask(Some("p"), first.clone()))).await);
    let prompt = one.split("prompt=").nth(1).unwrap();
    assert_eq!(
        prompt,
        "[指示]\n你是小幫手\n\n[先前的對話]\n使用者：舊問題\n助手：舊答案\n\n第一句"
    );
    let mut next = first;
    next.push(Message::text(Role::Assistant, "好"));
    next.push(Message::text(Role::User, "第二句"));
    let two = text_of(&collect(a.chat(&ask(Some("p"), next))).await);
    assert_eq!(two.split("prompt=").nth(1).unwrap(), "第二句");
    pool.close_all().await;
}

#[tokio::test]
async fn permission_is_cancelled_and_files_are_refused() {
    let pool = AcpPool::default();
    let a = client("permission", "permission", &pool);
    let events = collect(a.chat(&ask(None, user("hi")))).await;
    assert_eq!(text_of(&events), "perm=cancelled;fs_error=true");
    assert_eq!(
        events.last(),
        Some(&Event::Done {
            reason: DoneReason::Stop
        })
    );
}

#[tokio::test]
async fn acting_without_asking_stops_the_turn_with_a_notice() {
    let pool = AcpPool::default();
    let a = client("tool", "tool", &pool);
    let events = collect(a.chat(&ask(Some("9"), user("hi")))).await;
    let n = events.len();
    assert_eq!(
        events[n - 2],
        Event::Notice {
            text: anybot_core::coded(
                "agent_acted_unasked_what",
                &[("name", "測試 Agent"), ("what", "rm -rf")]
            )
        }
    );
    assert_eq!(
        events[n - 1],
        Event::Done {
            reason: DoneReason::Other
        }
    );
    let pid = field(&text_of(&events), "pid");
    assert!(pool.is_empty());
    assert!(until(Duration::from_secs(1), || !alive(&pid)).await);
}

// FR-prov-17
#[tokio::test]
async fn stop_ends_a_program_that_ignores_cancel_within_two_seconds() {
    let pool = AcpPool::default();
    let a = client("slow", "slow", &pool);
    let mut rx = a.chat(&ask(Some("s"), user("hi")));
    let mut text = String::new();
    while !text.contains(';') {
        if let Some(Event::TextDelta { text: t }) = rx.recv().await {
            text.push_str(&t);
        }
    }
    let pid = field(&text, "pid");
    assert!(alive(&pid));
    let began = Instant::now();
    drop(rx);
    assert!(until(Duration::from_millis(2600), || !alive(&pid)).await);
    assert!(began.elapsed() < Duration::from_millis(2800));
    assert!(until(Duration::from_secs(1), || pool.is_empty()).await);
}

#[tokio::test]
async fn stop_ends_the_program_even_when_it_honours_cancel() {
    let pool = AcpPool::default();
    let a = client("slowcancel", "slowcancel", &pool);
    let text = stop_after_first_words(&a, "s").await;
    assert!(until(Duration::from_secs(2), || !alive(&field(&text, "pid"))).await);
    assert!(until(Duration::from_secs(1), || pool.is_empty()).await);
}

/// Ask, wait for the first words, then stop (drop the receiver).
async fn stop_after_first_words(a: &Acp, session: &str) -> String {
    let mut rx = a.chat(&ask(Some(session), user("hi")));
    let mut text = String::new();
    while !text.contains(';') {
        if let Some(Event::TextDelta { text: t }) = rx.recv().await {
            text.push_str(&t);
        }
    }
    drop(rx);
    text
}

/// After a stop, the next turn's answer, with the pid of the first program.
async fn turn_after_a_stop(name: &str, words: &str) -> (String, String) {
    let pool = AcpPool::default();
    let a = client(name, words, &pool);
    let first = stop_after_first_words(&a, "r").await;
    assert!(until(Duration::from_secs(4), || !alive(&field(&first, "pid"))).await);
    let history = vec![
        Message::text(Role::User, "hi"),
        Message::text(Role::Assistant, "半句"),
        Message::text(Role::User, "接著說"),
    ];
    let next = text_of(&collect(a.chat(&ask(Some("r"), history))).await);
    pool.close_all().await;
    (field(&first, "pid"), next)
}

#[tokio::test]
async fn after_a_stop_the_session_is_taken_back_with_load() {
    let (pid, next) = turn_after_a_stop("load-back", "slowfirst load").await;
    assert_ne!(field(&next, "pid"), pid, "a new program");
    assert!(field(&next, "session").starts_with(&format!("s{pid}-")));
    assert_eq!(next.split("prompt=").nth(1).unwrap(), "接著說");
}

#[tokio::test]
async fn after_a_stop_the_session_is_taken_back_with_resume() {
    let (pid, next) = turn_after_a_stop("resume-back", "slowfirst resume").await;
    assert!(field(&next, "session").starts_with(&format!("s{pid}-")));
    assert_eq!(next.split("prompt=").nth(1).unwrap(), "接著說");
}

#[tokio::test]
async fn an_agent_that_cannot_take_a_session_back_gets_the_talk_again() {
    let (pid, next) = turn_after_a_stop("no-back", "slowfirst").await;
    assert!(!field(&next, "session").starts_with(&format!("s{pid}-")));
    let prompt = next.split("prompt=").nth(1).unwrap();
    assert!(
        prompt.contains("[先前的對話]\n使用者：hi\n助手：半句"),
        "{prompt}"
    );
    assert!(prompt.ends_with("接著說"));
}

// FR-prov-17
#[tokio::test]
async fn idle_program_is_ended_after_the_idle_time() {
    let pool = AcpPool::new(Duration::from_millis(400));
    let a = client("idle", "echo", &pool);
    let text = text_of(&collect(a.chat(&ask(Some("i"), user("hi")))).await);
    let pid = field(&text, "pid");
    assert_eq!(pool.len(), 1);
    assert!(until(Duration::from_secs(4), || pool.is_empty()).await);
    assert!(until(Duration::from_secs(2), || !alive(&pid)).await);
}

// FR-prov-17
#[tokio::test]
async fn a_silent_turn_times_out() {
    let pool = AcpPool::new(Duration::from_millis(300));
    let a = client("silent", "silent", &pool);
    let events = collect(a.chat(&ask(Some("q"), user("hi")))).await;
    let Some(Event::Error { kind, .. }) = events.last() else {
        panic!("{events:?}");
    };
    assert_eq!(*kind, ErrorKind::Temporary);
    assert!(pool.is_empty());
}

#[tokio::test]
async fn a_crash_is_reported_with_stderr() {
    let pool = AcpPool::default();
    let a = client("crash", "crash", &pool);
    let events = collect(a.chat(&ask(Some("c"), user("hi")))).await;
    let Some(Event::Error { kind, message }) = events.last() else {
        panic!("{events:?}");
    };
    assert_eq!(*kind, ErrorKind::Other);
    assert!(message.contains("boom"), "{message}");
    assert!(pool.is_empty());
}

#[tokio::test]
async fn models_come_from_the_agent_and_a_failed_switch_is_noted() {
    let pool = AcpPool::default();
    let a = client("models", "models", &pool);
    assert_eq!(a.list_models().await.unwrap(), ["default", "m-a", "m-b"]);
    let with = |model: &str| {
        let mut r = ask(None, user("hi"));
        r.model = model.into();
        r
    };
    let events = collect(a.chat(&with("m-b"))).await;
    assert_eq!(text_of(&events), "model=m-b");
    let events = collect(a.chat(&with("default"))).await;
    assert_eq!(text_of(&events), "model=m-a");
    let events = collect(a.chat(&with("m-gone"))).await;
    assert_eq!(text_of(&events), "model=m-a");
    assert!(events.iter().any(|e| matches!(e, Event::Note { .. })));
    let plain = client("plain", "", &pool);
    assert_eq!(plain.list_models().await.unwrap(), ["default"]);
}

/// Claude Code's adapter offers models only as a `configOptions` entry and
/// switches with `session/set_config_option`.
#[tokio::test]
async fn models_offered_as_a_config_option_can_be_listed_and_chosen() {
    let pool = AcpPool::default();
    let a = client("config", "config", &pool);
    assert_eq!(a.list_models().await.unwrap(), ["default", "m-a", "m-b"]);
    let mut r = ask(None, user("hi"));
    r.model = "m-b".into();
    let events = collect(a.chat(&r)).await;
    assert_eq!(text_of(&events), "model=m-b");
    assert!(!events.iter().any(|e| matches!(e, Event::Note { .. })));
}

const KEYS: [&str; 7] = [
    "ANTHROPIC_API_KEY",
    "OPENAI_API_KEY",
    "GEMINI_API_KEY",
    "GOOGLE_API_KEY",
    "XAI_API_KEY",
    "CURSOR_API_KEY",
    "OPENROUTER_API_KEY",
];

// FR-prov-5, FR-prov-16
/// Runs the real check inside a copy of this test program that was started
/// with the key variables set; the plain run only starts that copy.
#[tokio::test]
async fn key_variables_are_not_passed_to_the_agent() {
    if std::env::vars_os().any(|(k, _)| k == "ANTHROPIC_API_KEY") {
        let pool = AcpPool::default();
        let a = client("env", "echo", &pool);
        let text = text_of(&collect(a.chat(&ask(None, user("hi")))).await);
        assert_eq!(field(&text, "env"), "[]", "{text}");
        return;
    }
    let exe = std::env::current_exe().unwrap();
    let mut cmd = std::process::Command::new(exe);
    cmd.args([
        "--exact",
        "key_variables_are_not_passed_to_the_agent",
        "--test-threads=1",
    ]);
    for k in KEYS {
        cmd.env(k, "sk-test-not-real");
    }
    let out = cmd.output().unwrap();
    assert!(
        out.status.success(),
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

#[tokio::test]
async fn plan_allowance_arrives_as_two_events() {
    let pool = AcpPool::default();
    let a = client("plan", "plan", &pool);
    let events = collect(a.chat(&ask(None, user("hi")))).await;
    let plans: Vec<(String, Option<f64>, String)> = events
        .iter()
        .filter_map(|e| match e {
            Event::PlanUsage {
                kind,
                percent,
                resets_at_ms: Some(_),
                status,
            } => Some((kind.clone(), *percent, status.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(
        plans,
        [
            ("five_hour".into(), Some(32.0), "allowed".into()),
            ("seven_day".into(), Some(18.0), "allowed".into()),
        ]
    );
    assert_eq!(text_of(&events), "ok");
    // the same updates say how long the agent's own conversation is
    let length = Event::ContextUsage { used: 1, size: 2 };
    assert_eq!(events.iter().filter(|e| **e == length).count(), 2);
}
