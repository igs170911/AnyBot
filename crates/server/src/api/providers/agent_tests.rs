//! Tests of the external-agent helpers that need no running agent: its level, the test answer and failures.

use anybot_provider::{ErrorKind, Failure};
use anybot_store::NewProvider;

use super::*;
use crate::test_support::{temp_db, vault_of};

fn provider(kind: Option<&str>, launch: Option<&str>) -> Provider {
    Provider {
        id: 1,
        name: "agent".into(),
        protocol: "acp".into(),
        base_url: String::new(),
        mode: "agent".into(),
        agent_kind: kind.map(str::to_owned),
        launch: launch.map(str::to_owned),
        test_state: None,
        test_message: None,
        key_secret_id: None,
        models: Vec::new(),
        last_test_ok: None,
        created_ms: 0,
        plan: None,
    }
}

fn state(name: &str) -> AppState {
    let db = temp_db(name);
    AppState::new(db.clone(), vault_of(&db))
}

async fn saved_agent(state: &AppState, launch: &str) -> Provider {
    let new = NewProvider {
        name: "agent".into(),
        protocol: "acp".into(),
        base_url: String::new(),
        mode: "agent".into(),
        agent_kind: Some("claude".into()),
        launch: Some(launch.into()),
    };
    let id = state.db().add_provider(new).await.unwrap().id;
    state.db().get_provider(id).await.unwrap().unwrap()
}

#[test]
fn the_level_is_known_only_after_a_passing_test_that_recorded_one() {
    let mut p = provider(Some("claude"), None);
    assert_eq!(level_of(&p), None);
    p.test_message = Some("level:B".into());
    assert_eq!(level_of(&p), None, "never marked ok");
    p.test_state = Some("ok".into());
    assert_eq!(level_of(&p), Some("B"));
    p.test_message = Some("something else".into());
    assert_eq!(level_of(&p), None);
    p.test_message = Some("level:A".into());
    p.test_state = Some("error".into());
    assert_eq!(level_of(&p), None, "a later failure hides the old level");
}

#[test]
fn an_answer_has_the_state_level_agent_and_message() {
    let a = answer("login", Some("Fake"), "m");
    assert_eq!(
        a,
        json!({"state": "login", "level": "C", "agent": "Fake", "message": "m"})
    );
    assert_eq!(answer("error", None, "x")["agent"], Value::Null);
}

#[tokio::test]
async fn a_failure_is_worded_by_its_kind() {
    let s = state("agent-failed");
    let p = provider(Some("claude"), Some("no-such-agent-xyz --acp"));
    let acp = client(s.db(), s.acp(), &p).await.unwrap();
    let missing = failed(&acp, Failure::Missing);
    assert_eq!(
        (missing["state"].as_str(), missing["level"].as_str()),
        (Some("missing"), Some("C"))
    );
    assert!(
        missing["message"]
            .as_str()
            .unwrap()
            .contains("no-such-agent-xyz")
    );
    let login = failed(&acp, Failure::Login);
    assert_eq!(login["state"], "login");
    assert!(anybot_core::flat(login["message"].as_str().unwrap()).contains("claude auth login"));
    let other = failed(&acp, Failure::Failed("it crashed".into()));
    assert_eq!(
        (other["state"].as_str(), other["message"].as_str()),
        (Some("error"), Some("it crashed"))
    );
}

#[tokio::test]
async fn a_service_without_a_known_agent_kind_cannot_get_a_client() {
    let s = state("agent-unsupported");
    for kind in [None, Some("no-such-kind")] {
        let err = client(s.db(), s.acp(), &provider(kind, None))
            .await
            .err()
            .unwrap();
        assert_eq!(err.kind, ErrorKind::Unsupported);
    }
    assert!(
        client(s.db(), s.acp(), &provider(Some("claude"), None))
            .await
            .is_ok()
    );
}

#[tokio::test]
async fn testing_a_service_of_an_unknown_kind_says_error_and_records_nothing() {
    let s = state("agent-test-unknown");
    let mut p = saved_agent(&s, "x").await;
    p.agent_kind = Some("no-such-kind".into());
    let Json(out) = test(&s, &p).await.unwrap();
    assert_eq!(
        (out["state"].as_str(), out["agent"].clone()),
        (Some("error"), Value::Null)
    );
    let stored = s.db().get_provider(p.id).await.unwrap().unwrap();
    assert_eq!(stored.last_test_ok, None);
}

#[tokio::test]
async fn testing_a_missing_program_records_the_failure_with_the_service() {
    let s = state("agent-test-missing");
    let p = saved_agent(&s, "no-such-agent-xyz --acp").await;
    let Json(out) = test(&s, &p).await.unwrap();
    assert_eq!(out["state"], "missing");
    let stored = s.db().get_provider(p.id).await.unwrap().unwrap();
    assert_eq!(stored.test_state.as_deref(), Some("missing"));
    assert_eq!(stored.last_test_ok, Some(false));
    assert!(stored.models.is_empty());
    assert!(stored.test_message.unwrap().contains("no-such-agent-xyz"));
}
