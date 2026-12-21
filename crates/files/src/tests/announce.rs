//! Background commands tell the thread when they start and end (#292).

use std::time::Duration;

use serde_json::{Value, json};

use super::rig::{Rig, rig};

async fn bodies(r: &Rig, kind: &str) -> Vec<Value> {
    r.db.thread_events_of_kind(r.thread, kind, 0, u64::MAX)
        .await
        .unwrap()
        .iter()
        .map(|e| serde_json::from_str(&e.data.body).unwrap())
        .collect()
}

async fn ended(r: &Rig, n: usize) -> Vec<Value> {
    for _ in 0..100 {
        let got = bodies(r, "job.ended").await;
        if got.len() >= n {
            return got;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("no job.ended");
}

#[tokio::test]
async fn a_background_command_writes_when_it_starts_and_ends() {
    let r = rig("announce-end").await;
    let cmd = "sleep 1.5; echo audio_ready=/tmp/out.wav; exit 3";
    r.call("shell", json!({ "command": cmd, "timeout": 1 }))
        .await;
    let ended = ended(&r, 1).await;
    let started = bodies(&r, "job.started").await;
    assert_eq!(started[0]["id"], 1);
    assert_eq!(started[0]["command"], cmd);
    assert_eq!(started[0]["interactive"], false);
    assert_eq!(ended[0]["exit"], 3);
    assert!(ended[0]["by"].is_null());
    assert!(ended[0]["started_seq"].is_u64());
    assert!(
        ended[0]["tail"]
            .as_str()
            .unwrap_or_default()
            .contains("audio_ready=/tmp/out.wav"),
        "{:?}",
        ended[0]
    );
}

#[tokio::test]
async fn an_interactive_terminal_marks_interactive_and_job_ended_masks_secrets() {
    let r = rig("announce-pty-mask").await;
    let secret = "super-secret-audio-token-98765";
    r.vault
        .add_secret(
            &r.db,
            anybot_store::NewSecret {
                kind: anybot_store::Kind::CommandKey,
                name: "audio_key".into(),
                env_name: Some("AUDIO_KEY".into()),
                hint: String::new(),
                bots: vec![r.bot],
                value: secret.into(),
            },
        )
        .await
        .unwrap();
    r.call(
        "shell",
        json!({
            "command": "echo ready; sleep 1.2; echo done-{{secret:audio_key}}",
            "interactive": true,
        }),
    )
    .await;
    let ended = ended(&r, 1).await;
    let started = bodies(&r, "job.started").await;
    assert_eq!(started[0]["interactive"], true);
    let tail = ended[0]["tail"].as_str().unwrap_or_default();
    assert!(tail.contains("done-"), "{tail}");
    assert!(
        !tail.contains(secret) && tail.contains("●●●"),
        "secret leaked in job.ended tail: {tail}"
    );
}

#[tokio::test]
async fn who_stopped_a_background_command_is_written() {
    let r = rig("announce-stop").await;
    for _ in 0..2 {
        r.call("shell", json!({ "command": "sleep 30", "timeout": 1 }))
            .await;
    }
    r.call("terminal", json!({ "id": 1, "action": "stop" }))
        .await;
    r.files.stop_all_background(r.bot);
    let got = ended(&r, 2).await;
    let by = |id: u64| got.iter().find(|b| b["id"] == id).unwrap()["by"].clone();
    assert_eq!(by(1), "bot");
    assert_eq!(by(2), "user");
}
