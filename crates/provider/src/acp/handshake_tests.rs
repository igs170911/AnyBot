//! Tests of starting an agent (`initialize`, `session/new`, login, taking a session back, switching model),
//! against small shell scripts that answer like an agent would.

use std::path::{Path, PathBuf};
use std::time::Duration;

use anybot_core::flat;
use serde_json::{Value, json};

use super::{
    Caps, Probe, agent_label, auth_wait, gone_text, needs_login, read_models, start, start_with,
};
use crate::acp::level::Level;
use crate::acp::wire::RpcError;
use crate::acp::{AgentSpec, Failure};

pub(super) const WAIT: Duration = Duration::from_secs(10);

pub(super) fn dir(name: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/tmp/provider-handshake")
        .join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// The shell line that answers the request just read with `tail` (`"result":…` or `"error":…`).
pub(super) fn say(tail: &str) -> String {
    format!("printf '%s\\n' '{{\"jsonrpc\":\"2.0\",\"id\":'\"$id\"',{tail}}}'")
}

pub(super) fn result(v: &Value) -> String {
    say(&format!("\"result\":{v}"))
}

pub(super) fn error(code: i64, message: &str) -> String {
    say(&format!(
        "\"error\":{{\"code\":{code},\"message\":\"{message}\"}}"
    ))
}

/// A spec whose program answers each method with the shell in `cases`; anything else is not answered.
pub(super) fn agent(d: &Path, kind: &str, cases: &[(&str, String)]) -> AgentSpec {
    let mut script = String::from(
        "n=0\nwhile IFS= read -r line; do\nid=$(printf '%s' \"$line\" | sed 's/.*\"id\":\\([0-9][0-9]*\\).*/\\1/')\ncase \"$line\" in\n",
    );
    for (method, body) in cases {
        script.push_str(&format!(
            "*'\"method\":\"{method}\"'*) n=$((n+1))\n{body}\n;;\n"
        ));
    }
    script.push_str("esac\ndone\n");
    let file = d.join("agent.sh");
    std::fs::write(&file, script).unwrap();
    AgentSpec {
        key: "t".into(),
        name: "Test".into(),
        command: format!("/bin/sh {}", file.display()),
        login: "test login".into(),
        kind: kind.into(),
    }
}

pub(super) fn init(extra: &Value) -> String {
    let mut v = json!({"agentInfo": {"name": "scripted", "version": "1.2"}});
    for (k, x) in extra.as_object().unwrap() {
        v[k] = x.clone();
    }
    result(&v)
}

pub(super) fn basic(d: &Path) -> AgentSpec {
    agent(
        d,
        "fake",
        &[
            ("initialize", init(&json!({}))),
            ("session/new", result(&json!({"sessionId": "s-1"}))),
        ],
    )
}

#[test]
fn a_login_is_needed_for_code_32000_or_any_auth_word_in_any_case() {
    let e = |code: i64, m: &str| RpcError {
        code,
        message: m.into(),
    };
    assert!(needs_login(&e(-32000, "whatever")));
    assert!(needs_login(&e(1, "Authentication required")));
    assert!(needs_login(&e(1, "please AUTHORIZE first")));
    assert!(!needs_login(&e(-32602, "bad params")));
}

#[test]
fn gone_text_adds_the_tail_only_when_there_is_one() {
    assert_eq!(flat(&gone_text("")), "agent_gone");
    assert_eq!(flat(&gone_text("boom")), "agent_gone_tail(tail=boom)");
}

#[test]
fn the_label_is_title_or_name_with_the_version() {
    assert_eq!(
        agent_label(&json!({"agentInfo": {"title": "Pretty", "name": "raw", "version": "2"}})),
        "Pretty 2"
    );
    assert_eq!(agent_label(&json!({"agentInfo": {"name": "raw"}})), "raw");
    assert_eq!(agent_label(&json!({})), "Agent");
}

#[test]
fn models_come_from_the_config_option_when_there_is_one() {
    let new = json!({
        "configOptions": [
            {"id": "mode", "options": [{"value": "x"}]},
            {"id": "model", "category": "model", "currentValue": "m2", "options": [{"value": "m1"}, {"value": "m2"}]},
        ],
        "models": {"availableModels": [{"modelId": "old"}], "currentModelId": "old"},
    });
    assert_eq!(
        read_models(&new),
        (
            vec!["m1".into(), "m2".into()],
            Some("m2".into()),
            Some("model".into())
        )
    );
    let by_id = json!({"configOptions": [{"id": "model", "options": [{"value": "z"}]}]});
    assert_eq!(
        read_models(&by_id),
        (vec!["z".into()], None, Some("model".into()))
    );
}

#[test]
fn models_fall_back_to_the_older_models_field_and_then_to_nothing() {
    let new = json!({"models": {"availableModels": [{"modelId": "a"}, {"name": "no id"}, {"modelId": "b"}], "currentModelId": "b"}});
    assert_eq!(
        read_models(&new),
        (vec!["a".into(), "b".into()], Some("b".into()), None)
    );
    assert_eq!(read_models(&json!({"models": {}})), (vec![], None, None));
    assert_eq!(read_models(&json!({})), (vec![], None, None));
    assert_eq!(
        read_models(&json!({"configOptions": [{"id": "other"}]})),
        (vec![], None, None)
    );
}

#[test]
fn what_an_agent_can_take_back_is_read_from_its_capabilities() {
    let c = Caps::read(&json!({"agentCapabilities": {"loadSession": true}}));
    assert!(c.load && !c.resume && c.any());
    let c = Caps::read(&json!({"agentCapabilities": {"sessionCapabilities": {"resume": {}}}}));
    assert!(!c.load && c.resume && c.any());
    let c = Caps::read(
        &json!({"agentCapabilities": {"loadSession": false, "sessionCapabilities": {"resume": null}}}),
    );
    assert!(!c.any());
    assert!(!Caps::read(&json!({})).any());
}

#[tokio::test]
async fn a_started_agent_gives_its_label_session_and_level() {
    let d = dir("ok");
    let spec = agent(
        &d,
        "fake",
        &[
            (
                "initialize",
                init(
                    &json!({"agentCapabilities": {"mcpCapabilities": {"http": true}, "loadSession": true}}),
                ),
            ),
            (
                "session/new",
                result(
                    &json!({"sessionId": "s-9", "models": {"availableModels": [{"modelId": "fast"}], "currentModelId": "fast"}}),
                ),
            ),
        ],
    );
    let s = start(&spec, &d, WAIT).await.unwrap();
    assert_eq!(s.session_id, "s-9");
    assert!(!s.resumed && s.caps.load);
    assert_eq!(
        s.probe,
        Probe {
            agent: "scripted 1.2".into(),
            models: vec!["fast".into()],
            current_model: Some("fast".into()),
            model_option: None,
            level: Level::B
        }
    );
}

#[tokio::test]
async fn an_agent_without_http_mcp_is_level_c() {
    let d = dir("levelc");
    let s = start(&basic(&d), &d, WAIT).await.unwrap();
    assert_eq!(s.probe.level, Level::C);
    assert!(s.probe.models.is_empty());
}

#[tokio::test]
async fn a_program_that_is_not_installed_is_missing() {
    let d = dir("missing");
    let mut spec = basic(&d);
    spec.command = "/no/such/agent".into();
    assert_eq!(start(&spec, &d, WAIT).await.err(), Some(Failure::Missing));
}

#[tokio::test]
async fn an_answer_with_no_session_id_is_a_failure() {
    let d = dir("nosession");
    let spec = agent(
        &d,
        "fake",
        &[
            ("initialize", init(&json!({}))),
            ("session/new", result(&json!({}))),
        ],
    );
    let Err(Failure::Failed(text)) = start(&spec, &d, WAIT).await else {
        panic!("not a failure");
    };
    assert_eq!(flat(&text), "agent_no_session");
}

#[tokio::test]
async fn an_error_from_the_agent_is_reported_with_its_message() {
    let d = dir("rpcerror");
    let spec = agent(&d, "fake", &[("initialize", error(-32602, "bad version"))]);
    let Err(Failure::Failed(text)) = start(&spec, &d, WAIT).await else {
        panic!("not a failure");
    };
    assert_eq!(flat(&text), "agent_error(why=bad version)");
}

#[tokio::test]
async fn a_login_error_on_initialize_asks_the_user_to_log_in() {
    let d = dir("initlogin");
    let spec = agent(&d, "fake", &[("initialize", error(-32000, "sign in"))]);
    assert_eq!(start(&spec, &d, WAIT).await.err(), Some(Failure::Login));
}

#[tokio::test]
async fn an_agent_that_exits_is_gone_and_its_stderr_is_given() {
    let d = dir("gone");
    let file = d.join("dies.sh");
    std::fs::write(&file, "read line\necho 'no config found' >&2\nexit 1\n").unwrap();
    let mut spec = basic(&d);
    spec.command = format!("/bin/sh {}", file.display());
    let Err(Failure::Failed(text)) = start(&spec, &d, WAIT).await else {
        panic!("not a failure");
    };
    assert_eq!(flat(&text), "agent_gone_tail(tail=no config found)");
}

#[tokio::test]
async fn an_agent_that_never_answers_is_slow() {
    let d = dir("slow");
    let spec = agent(&d, "fake", &[]);
    let Err(Failure::Failed(text)) = start(&spec, &d, Duration::from_millis(300)).await else {
        panic!("not a failure");
    };
    assert_eq!(flat(&text), "agent_slow");
}

#[tokio::test]
async fn session_new_asking_for_login_is_retried_after_authenticate() {
    let d = dir("auth");
    let log = d.join("calls.txt");
    let new = format!(
        "echo new >> {log}\nif [ -e {d}/authed ]; then {ok}; else {err}; fi",
        log = log.display(),
        d = d.display(),
        ok = result(&json!({"sessionId": "after-login"})),
        err = error(-32000, "login first"),
    );
    let auth = format!(
        "echo auth >> {}\ntouch {}/authed\n{}",
        log.display(),
        d.display(),
        result(&json!({}))
    );
    let spec = agent(
        &d,
        "fake",
        &[
            (
                "initialize",
                init(&json!({"authMethods": [{"id": "oauth-personal"}]})),
            ),
            ("session/new", new),
            ("authenticate", auth),
        ],
    );
    let s = start(&spec, &d, WAIT).await.unwrap();
    assert_eq!(s.session_id, "after-login");
    assert_eq!(std::fs::read_to_string(&log).unwrap(), "new\nauth\nnew\n");
}

#[tokio::test]
async fn a_login_error_with_no_method_to_call_by_itself_asks_the_user() {
    let d = dir("nomethod");
    let spec = agent(
        &d,
        "fake",
        &[
            (
                "initialize",
                init(&json!({"authMethods": [{"id": "a"}, {"id": "b"}]})),
            ),
            ("session/new", error(-32000, "login")),
        ],
    );
    assert_eq!(start(&spec, &d, WAIT).await.err(), Some(Failure::Login));
}

#[tokio::test]
async fn a_failed_authenticate_asks_the_user_to_log_in() {
    let d = dir("authfail");
    let spec = agent(
        &d,
        "fake",
        &[
            (
                "initialize",
                init(&json!({"authMethods": [{"id": "only"}]})),
            ),
            ("session/new", error(-32000, "login")),
            ("authenticate", error(-1, "nope")),
        ],
    );
    assert_eq!(start(&spec, &d, WAIT).await.err(), Some(Failure::Login));
}

#[tokio::test]
async fn the_agent_asking_for_things_while_starting_is_refused() {
    let d = dir("refuse");
    let reply_file = d.join("our-reply.json");
    let body = format!(
        "printf '%s\\n' '{{\"jsonrpc\":\"2.0\",\"id\":77,\"method\":\"fs/read_text_file\",\"params\":{{}}}}'\nread answer\nprintf '%s\\n' \"$answer\" > {}\n{}",
        reply_file.display(),
        result(&json!({}))
    );
    let spec = agent(
        &d,
        "fake",
        &[
            ("initialize", body),
            ("session/new", result(&json!({"sessionId": "s"}))),
        ],
    );
    start(&spec, &d, WAIT).await.unwrap();
    let ours: Value = serde_json::from_str(&std::fs::read_to_string(&reply_file).unwrap()).unwrap();
    assert_eq!(ours["id"], 77);
    assert_eq!(ours["error"]["code"], -32601, "{ours}");
}

// FR-prov-16
#[tokio::test]
async fn meta_and_the_mcp_server_travel_with_session_new() {
    let d = dir("meta");
    let seen = d.join("new.json");
    let new = format!(
        "printf '%s\\n' \"$line\" > {}\n{}",
        seen.display(),
        result(&json!({"sessionId": "s"}))
    );
    let spec = agent(
        &d,
        "fake",
        &[("initialize", init(&json!({}))), ("session/new", new)],
    );
    let mcp = json!({"name": "anybot", "type": "http", "url": "http://x"});
    start_with(
        &spec,
        &d,
        WAIT,
        Some(json!({"raw": true})),
        None,
        Some(&mcp),
    )
    .await
    .unwrap();
    let sent: Value = serde_json::from_str(&std::fs::read_to_string(&seen).unwrap()).unwrap();
    assert_eq!(sent["params"]["_meta"], json!({"raw": true}));
    assert_eq!(sent["params"]["mcpServers"], json!([mcp]));
    assert_eq!(sent["params"]["cwd"], d.to_string_lossy().as_ref());
}

#[path = "handshake_resume_tests.rs"]
mod resume;

#[test]
fn authenticate_is_not_waited_for_as_long_as_the_rest() {
    assert_eq!(auth_wait(Duration::from_secs(120)), Duration::from_secs(8));
    assert_eq!(auth_wait(Duration::from_secs(5)), Duration::from_secs(5));
}

#[tokio::test]
async fn an_authenticate_that_never_answers_asks_the_user_to_log_in() {
    let d = dir("authhang");
    let spec = agent(
        &d,
        "fake",
        &[
            (
                "initialize",
                init(&json!({"authMethods": [{"id": "oauth-personal"}]})),
            ),
            ("session/new", error(-32000, "login")),
        ],
    );
    assert_eq!(
        start(&spec, &d, Duration::from_millis(400)).await.err(),
        Some(Failure::Login)
    );
}
