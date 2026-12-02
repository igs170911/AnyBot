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

// FR-sec-8, NFR-act-6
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

// FR-sec-8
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

// FR-sec-9, FR-sec-10
#[tokio::test]
async fn vault_list_shows_only_what_a_bot_may_know() {
    let r = rig("vault-list").await;
    let add = |kind: Kind, name: &str, fields: serde_json::Value, hint: &str| {
        let s = NewSecret {
            kind,
            name: name.into(),
            env_name: None,
            hint: hint.into(),
            bots: Vec::new(),
            value: fields.to_string(),
        };
        let (vault, db) = (r.vault.clone(), r.db.clone());
        async move { vault.add_secret(&db, s).await.unwrap() }
    };
    add(
        Kind::Login,
        "threads",
        json!({"sites": ["https://threads.net"], "username": "me", "password": "Hunter2-secret", "totp": "GEZDGNBVGY3TQOJQ"}),
        "post here",
    )
    .await;
    add(
        Kind::Card,
        "visa",
        json!({"number": "4242424242424242", "expiry": "12/29", "cvv": "987", "holder": "Dan Holder"}),
        "",
    )
    .await;
    add(
        Kind::Contact,
        "home",
        json!({"name": "Dan Name", "phone": "0912345678", "email": "dan@example.com", "address": "1 Road"}),
        "",
    )
    .await;
    r.vault
        .add_secret(
            &r.db,
            NewSecret {
                kind: Kind::ServiceKey,
                name: "internal".into(),
                env_name: None,
                hint: String::new(),
                bots: Vec::new(),
                value: "sk-internal-key-value".into(),
            },
        )
        .await
        .unwrap();
    let o = r.call("vault_list", json!({})).await;
    assert!(!o.is_error, "{}", o.text);
    for want in [
        "threads.net",
        "me",
        "post here",
        "visa",
        "4242",
        "12/29",
        "home",
    ] {
        assert!(o.text.contains(want), "{want} missing: {}", o.text);
    }
    for never in [
        "Hunter2-secret",
        "GEZDGNBV",
        "4242424242424242",
        "987",
        "Dan Holder",
        "0912345678",
        "dan@example.com",
        "1 Road",
        "sk-internal",
        "internal",
    ] {
        assert!(!o.text.contains(never), "{never} leaked: {}", o.text);
    }
    let cards = r.call("vault_list", json!({"kind": "card"})).await;
    assert!(cards.text.contains("visa") && !cards.text.contains("threads"));
    let found = r.call("vault_list", json!({"query": "THREADS"})).await;
    assert!(found.text.contains("threads") && !found.text.contains("visa"));
    assert!(r.call("vault_list", json!({"kind": "nope"})).await.is_error);
}

// NFR-files-6, FR-sec-8
#[tokio::test]
async fn a_secret_is_never_in_the_command_line_ps_shows() {
    let r = rig("secret-argv").await;
    add(&r, vec![r.bot]).await;
    // the shell writes its own command line (what `ps` shows) and the value it got
    let cmd = "tr '\\0' ' ' < /proc/$$/cmdline > argv.txt; printf %s {{secret:github}} > a.txt; \
               printf %s '{{secret:github}}' > b.txt; printf %s \"x{{secret:github}}\" > c.txt";
    let o = r.call("shell", json!({ "command": cmd })).await;
    assert!(!o.is_error, "{}", o.text);
    let argv = std::fs::read_to_string(r.path("argv.txt")).unwrap();
    assert!(
        argv.contains("ANYBOT_SECRET_1") && !argv.contains(CANARY),
        "{argv}"
    );
    let read = |f: &str| std::fs::read_to_string(r.path(f)).unwrap();
    assert_eq!(read("a.txt"), CANARY);
    assert_eq!(read("b.txt"), CANARY);
    assert_eq!(read("c.txt"), format!("x{CANARY}"));
    // each use is in the activity log, without the value
    let events = r.db.read_since(0, 1000).await.unwrap();
    let uses: Vec<_> = events
        .iter()
        .filter(|e| e.data.kind == "secret" && e.data.body.contains("\"use\""))
        .collect();
    assert_eq!(uses.len(), 1);
    assert!(uses[0].data.body.contains("github"));
    assert!(events.iter().all(|e| !e.data.body.contains(CANARY)));
}

// FR-sec-10
#[tokio::test]
async fn vault_list_names_only_the_command_keys_this_bot_may_use() {
    let r = rig("vault-list-bot").await;
    add(&r, vec![]).await;
    let o = r.call("vault_list", json!({})).await;
    assert!(!o.text.contains("github"), "{}", o.text);
    let other = r.vault.list_secrets(&r.db).await.unwrap()[0].id;
    r.vault.delete_secret(&r.db, other).await.unwrap();
    add(&r, vec![r.bot]).await;
    let o = r.call("vault_list", json!({})).await;
    assert!(
        o.text.contains("github") && o.text.contains("GITHUB_TOKEN"),
        "{}",
        o.text
    );
    assert!(!o.text.contains(CANARY));
}
