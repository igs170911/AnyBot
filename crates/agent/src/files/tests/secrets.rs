//! Secrets in commands: filled in at run time, never shown, masked in output.

use serde_json::json;

use super::rig::rig;
use anybot_store::{Kind, NewSecret};

const CANARY: &str = "ghp_canary_value_12345";

async fn add(r: &super::rig::Rig, bots: Vec<i64>) {
    r.vault
        .add_secret(
            &r.db,
            NewSecret {
                kind: Kind::CommandKey,
                name: "github".into(),
                env_name: Some("GITHUB_TOKEN".into()),
                hint: String::new(),
                bots,
                value: CANARY.into(),
            },
        )
        .await
        .unwrap();
}

#[tokio::test]
async fn placeholders_are_filled_in_and_output_is_masked() {
    let r = rig("secret").await;
    add(&r, vec![r.bot]).await;
    // really used: the comparison only succeeds with the value
    let cmd = format!(
        "test \"{{{{secret:github}}}}\" = {CANARY} && echo matched; echo {{{{secret:github}}}}; echo $GITHUB_TOKEN"
    );
    let o = r
        .call("shell", json!({ "command": cmd, "env": ["github"] }))
        .await;
    assert!(!o.is_error, "{}", o.text);
    assert!(o.text.contains("matched"), "{}", o.text);
    assert!(
        !o.text.contains(CANARY) && o.text.contains("●●●"),
        "{}",
        o.text
    );
    // a file with the value in it is masked when read back
    r.write("n.txt", &format!("token={CANARY}\n"));
    let o = r.call("read_file", json!({ "path": "n.txt" })).await;
    assert!(!o.text.contains(CANARY) && o.text.contains("●●●"));
    // not even the progress lines or the events carry it
    let events = r.db.thread_history(r.thread).await.unwrap();
    assert!(events.iter().all(|e| !e.data.body.contains(CANARY)));
}

#[tokio::test]
async fn a_secret_the_bot_may_not_use_stops_the_command() {
    let r = rig("secret-no").await;
    add(&r, vec![]).await;
    let o = r
        .call(
            "shell",
            json!({ "command": "echo ran > ran.txt; echo {{secret:github}}" }),
        )
        .await;
    assert!(o.is_error, "{}", o.text);
    assert!(!r.path("ran.txt").exists());
    let o = r
        .call("shell", json!({ "command": "echo {{secret:nope}}" }))
        .await;
    assert!(o.is_error);
    assert!(!r.path("ran.txt").exists());
}
