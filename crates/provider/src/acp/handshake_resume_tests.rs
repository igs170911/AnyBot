//! Tests of taking a parked session back, the mode of an agent's kind, and switching the model.

use std::path::Path;
use std::time::Duration;

use serde_json::{Value, json};

use super::{WAIT, agent, basic, dir, error, init, result};
use crate::acp::handshake::{Parked, request_ok, set_model, start, start_with};
use crate::acp::wire::Peer;

fn parked() -> Parked {
    Parked {
        session_id: "old-7".into(),
        models: vec!["kept".into()],
        model: Some("kept".into()),
        model_option: Some("model".into()),
    }
}

#[tokio::test]
async fn a_parked_session_is_taken_back_with_resume_when_offered_and_keeps_its_models() {
    let d = dir("resume");
    let seen = d.join("resume.json");
    let take = format!(
        "printf '%s\\n' \"$line\" > {}\n{}",
        seen.display(),
        result(&json!({}))
    );
    let spec = agent(
        &d,
        "fake",
        &[
            (
                "initialize",
                init(
                    &json!({"agentCapabilities": {"loadSession": true, "sessionCapabilities": {"resume": {}}}}),
                ),
            ),
            ("session/resume", take),
            ("session/load", result(&json!({}))),
            ("session/new", result(&json!({"sessionId": "fresh"}))),
        ],
    );
    let s = start_with(&spec, &d, WAIT, None, Some(&parked()), None)
        .await
        .unwrap();
    assert!(s.resumed);
    assert_eq!(s.session_id, "old-7");
    assert_eq!(s.probe.models, ["kept"]);
    assert_eq!(s.probe.current_model.as_deref(), Some("kept"));
    assert_eq!(s.probe.model_option.as_deref(), Some("model"));
    let sent: Value = serde_json::from_str(&std::fs::read_to_string(&seen).unwrap()).unwrap();
    assert_eq!(sent["params"]["sessionId"], "old-7");
}

#[tokio::test]
async fn load_is_used_when_there_is_no_resume_and_the_answer_models_win() {
    let d = dir("load");
    let spec = agent(
        &d,
        "fake",
        &[
            (
                "initialize",
                init(&json!({"agentCapabilities": {"loadSession": true}})),
            ),
            (
                "session/load",
                result(
                    &json!({"models": {"availableModels": [{"modelId": "new-a"}], "currentModelId": "new-a"}}),
                ),
            ),
        ],
    );
    let s = start_with(&spec, &d, WAIT, None, Some(&parked()), None)
        .await
        .unwrap();
    assert!(s.resumed);
    assert_eq!(s.probe.models, ["new-a"]);
    assert_eq!(s.probe.current_model.as_deref(), Some("new-a"));
}

#[tokio::test]
async fn when_taking_back_is_refused_or_not_offered_a_new_session_is_made() {
    let d = dir("fallback");
    let refused = agent(
        &d,
        "fake",
        &[
            (
                "initialize",
                init(&json!({"agentCapabilities": {"loadSession": true}})),
            ),
            ("session/load", error(-32602, "unknown session")),
            ("session/new", result(&json!({"sessionId": "fresh"}))),
        ],
    );
    let s = start_with(&refused, &d, WAIT, None, Some(&parked()), None)
        .await
        .unwrap();
    assert_eq!((s.resumed, s.session_id.as_str()), (false, "fresh"));
    let d2 = dir("fallback2");
    let s = start_with(&basic(&d2), &d2, WAIT, None, Some(&parked()), None)
        .await
        .unwrap();
    assert_eq!((s.resumed, s.session_id.as_str()), (false, "s-1"));
}

#[tokio::test]
async fn the_mode_of_the_kind_is_asked_for_after_session_new() {
    let d = dir("mode");
    let seen = d.join("mode.json");
    let set = format!(
        "printf '%s\\n' \"$line\" > {}\n{}",
        seen.display(),
        result(&json!({}))
    );
    let made = json!({"sessionId": "s", "modes": {"availableModes": [{"id": "default"}, {"id": "plan"}], "currentModeId": "plan"}});
    let spec = agent(
        &d,
        "claude",
        &[
            ("initialize", init(&json!({}))),
            ("session/new", result(&made)),
            ("session/set_mode", set),
        ],
    );
    start(&spec, &d, WAIT).await.unwrap();
    let sent: Value = serde_json::from_str(&std::fs::read_to_string(&seen).unwrap()).unwrap();
    assert_eq!(
        sent["params"],
        json!({"sessionId": "s", "modeId": "default"})
    );
}

async fn peer_of(d: &Path, cases: &[(&str, String)]) -> Peer {
    let spec = agent(d, "fake", cases);
    Peer::spawn(&spec.command, d, &[]).await.unwrap()
}

#[tokio::test]
async fn request_ok_says_whether_the_agent_answered_without_error() {
    let d = dir("requestok");
    let mut p = peer_of(&d, &[("good", result(&json!({}))), ("bad", error(1, "no"))]).await;
    assert!(request_ok(&mut p, "good", json!({}), WAIT).await);
    assert!(!request_ok(&mut p, "bad", json!({}), WAIT).await);
    assert!(!request_ok(&mut p, "unanswered", json!({}), Duration::from_millis(200)).await);
}

#[tokio::test]
async fn set_model_uses_the_config_option_when_there_is_one_and_set_model_otherwise() {
    let d = dir("setmodel");
    let seen = d.join("seen.txt");
    let log = |name: &str| format!("echo {name} >> {}\n{}", seen.display(), result(&json!({})));
    let mut p = peer_of(
        &d,
        &[
            ("session/set_config_option", log("option")),
            ("session/set_model", log("model")),
        ],
    )
    .await;
    assert!(set_model(&mut p, "s", Some("model-opt"), "m1", WAIT).await);
    assert!(set_model(&mut p, "s", None, "m2", WAIT).await);
    assert_eq!(std::fs::read_to_string(&seen).unwrap(), "option\nmodel\n");
}

#[tokio::test]
async fn set_model_is_false_when_refused() {
    let d = dir("setmodelno");
    let mut p = peer_of(&d, &[("session/set_model", error(-32602, "unknown model"))]).await;
    assert!(!set_model(&mut p, "s", None, "zzz", WAIT).await);
}
