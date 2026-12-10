//! Tests of the secret records, recovery key, output filter and command placeholders.

use std::sync::Arc;

use super::key_source::{FileSource, Key, KeySource};
use super::tests::{CANARY, Memory};
use super::{Error, Vault};
use crate::test_support::temp_dir;
use crate::{Db, NewProvider};

fn memory_vault() -> (Vault, Arc<Memory>) {
    let m = Arc::new(Memory::default());
    (Vault::new(m.clone()), m)
}

fn command_key(name: &str, env: &str, value: &str, bots: Vec<i64>) -> super::NewSecret {
    super::NewSecret {
        kind: super::Kind::CommandKey,
        name: name.to_owned(),
        env_name: Some(env.to_owned()),
        hint: String::new(),
        bots,
        value: value.to_owned(),
    }
}

async fn make_bot(db: &Db, name: &str) -> i64 {
    db.create_bot(crate::NewBot {
        name: name.into(),
        description: String::new(),
        instructions: String::new(),
        face: anybot_core::face_from_name(name),
        pinned: true,
        sort: None,
        group_id: None,
    })
    .await
    .unwrap()
    .id
}

#[tokio::test]
async fn old_secrets_still_open_after_migration() {
    let dir = temp_dir("secret-migrate");
    let key: Key = [5; 32];
    {
        // A database as M1 left it: version 22, rows sealed in the v1 format.
        let old = Db::open_with(&dir, &crate::MIGRATIONS[..22]).unwrap();
        let sealed = super::seal(&key, 1, CANARY).unwrap();
        old.write(move |c| {
            c.execute(
                "INSERT INTO secrets (id, kind, name, nonce, ciphertext, created_ms, updated_ms)
                 VALUES (1, 'service_key', 'old', ?1, ?2, 1, 1)",
                rusqlite::params![sealed.0, sealed.1],
            )?;
            Ok(())
        })
        .await
        .unwrap();
    }
    let db = Db::open(&dir).unwrap();
    let source = Arc::new(Memory::default());
    source.create(&key).unwrap();
    let vault = Vault::new(source);
    assert_eq!(
        vault.reveal_for_request(&db, 1).await.unwrap().as_deref(),
        Some(CANARY)
    );
    let listed = vault.list_secrets(&db).await.unwrap();
    assert_eq!(
        (listed[0].name.as_str(), listed[0].kind.as_str()),
        ("old", "service_key")
    );
}

#[tokio::test]
async fn add_edit_delete_and_never_list_values() {
    let db = Db::open(&temp_dir("secret-crud")).unwrap();
    let (vault, _) = memory_vault();
    let id = vault
        .add_secret(&db, command_key("github", "GITHUB_TOKEN", CANARY, vec![]))
        .await
        .unwrap();
    // Same name twice, a bad variable name, an empty value: all refused.
    assert!(
        vault
            .add_secret(&db, command_key("github", "X", "v", vec![]))
            .await
            .is_err()
    );
    assert!(
        vault
            .add_secret(&db, command_key("a", "1BAD", "v", vec![]))
            .await
            .is_err()
    );
    assert!(
        vault
            .add_secret(&db, command_key("b", "B", "", vec![]))
            .await
            .is_err()
    );
    let listed = format!("{:?}", vault.list_secrets(&db).await.unwrap());
    assert!(!listed.contains("canary"), "{listed}");
    // Edit: the value is write-only; replacing it changes what opens.
    let patch = super::SecretPatch {
        value: Some("new-value-1".to_owned()),
        hint: Some("給 gh 用".to_owned()),
        ..Default::default()
    };
    assert!(vault.update_secret(&db, id, patch).await.unwrap());
    assert_eq!(
        vault.reveal_for_request(&db, id).await.unwrap().as_deref(),
        Some("new-value-1")
    );
    assert_eq!(
        vault.secret_info(&db, id).await.unwrap().unwrap().hint,
        "給 gh 用"
    );
    assert!(
        !vault
            .update_secret(&db, id + 50, Default::default())
            .await
            .unwrap()
    );
    // A service key in use cannot be deleted; a free secret can.
    let p = db
        .add_provider(NewProvider::api("x", "anthropic", "http://h"))
        .await
        .unwrap();
    vault
        .set_provider_key(&db, p.id, "x", "k-in-use")
        .await
        .unwrap();
    let key_id = db
        .get_provider(p.id)
        .await
        .unwrap()
        .unwrap()
        .key_secret_id
        .unwrap();
    assert!(matches!(
        vault.delete_secret(&db, key_id).await,
        Err(Error::SecretInUse(_))
    ));
    assert!(vault.delete_secret(&db, id).await.unwrap());
    assert!(!vault.delete_secret(&db, id).await.unwrap());
}

#[tokio::test]
async fn recovery_key_unlocks_another_machine() {
    let db = Db::open(&temp_dir("secret-recovery")).unwrap();
    let (vault, _) = memory_vault();
    let id = vault.put(&db, "a", CANARY).await.unwrap();
    assert!(!vault.recovery_acknowledged(&db).await.unwrap());
    let words = vault.recovery_words(&db).await.unwrap();
    assert_eq!(words.split(' ').count(), 24);
    vault.acknowledge_recovery(&db).await.unwrap();
    assert!(vault.recovery_acknowledged(&db).await.unwrap());
    // Same data on a machine with no key: locked, and no new key is made.
    let (other, source) = memory_vault();
    assert!(matches!(
        other.key_state(&db).await.unwrap(),
        super::KeyState::Locked(_)
    ));
    // Wrong words (a valid phrase for another key): refused, nothing stored.
    let wrong = Vault::new(Arc::new(Memory::default()));
    let wrong_db = Db::open(&temp_dir("secret-recovery-2")).unwrap();
    let wrong_words = wrong.recovery_words(&wrong_db).await.unwrap();
    assert!(other.restore_from_words(&db, &wrong_words).await.is_err());
    assert!(
        other
            .restore_from_words(&db, "abandon abandon")
            .await
            .is_err()
    );
    assert_eq!(*source.key.lock().unwrap(), None);
    // Right words: unlocked, key stored, secrets open.
    other.restore_from_words(&db, &words).await.unwrap();
    assert_eq!(other.key_state(&db).await.unwrap(), super::KeyState::Ready);
    assert!(source.key.lock().unwrap().is_some());
    assert_eq!(
        other.reveal_for_request(&db, id).await.unwrap().as_deref(),
        Some(CANARY)
    );
}

#[tokio::test]
async fn recovery_replaces_a_wrong_key_in_a_file() {
    let dir = temp_dir("secret-recovery-file");
    let db = Db::open(&dir).unwrap();
    let good = Vault::new(Arc::new(FileSource::new(&dir)));
    let id = good.put(&db, "a", CANARY).await.unwrap();
    let words = good.recovery_words(&db).await.unwrap();
    std::fs::write(dir.join("master.key"), "cd".repeat(32)).unwrap();
    let broken = Vault::new(Arc::new(FileSource::new(&dir)));
    assert!(broken.reveal_for_request(&db, id).await.is_err());
    broken.restore_from_words(&db, &words).await.unwrap();
    assert_eq!(
        broken.reveal_for_request(&db, id).await.unwrap().as_deref(),
        Some(CANARY)
    );
    let fresh = Vault::new(Arc::new(FileSource::new(&dir)));
    assert_eq!(
        fresh.reveal_for_request(&db, id).await.unwrap().as_deref(),
        Some(CANARY)
    );
}

#[tokio::test]
async fn redactor_follows_the_secrets_and_nothing_leaks_to_disk() {
    let dir = temp_dir("secret-redact");
    let db = Db::open(&dir).unwrap();
    let (vault, _) = memory_vault();
    assert!(vault.redactor(&db).await.unwrap().is_empty());
    let id = vault
        .add_secret(&db, command_key("github", "GH", CANARY, vec![]))
        .await
        .unwrap();
    let r = vault.redactor(&db).await.unwrap();
    assert_eq!(
        r.redact(&format!("token={CANARY}!")),
        "token=●●●（秘密：github）!"
    );
    // Changing the value changes the filter at once.
    let patch = super::SecretPatch {
        value: Some("sk-second-value".to_owned()),
        ..Default::default()
    };
    vault.update_secret(&db, id, patch).await.unwrap();
    let r = vault.redactor(&db).await.unwrap();
    assert!(r.redact(CANARY).contains("canary"));
    assert!(!r.redact("sk-second-value").contains("second"));
    // NFR-sec-1: the plaintext is nowhere in the database files.
    let _ = db
        .read(|c| Ok(c.execute_batch("PRAGMA wal_checkpoint(TRUNCATE)")?))
        .await;
    for entry in std::fs::read_dir(&dir).unwrap().flatten() {
        if entry.path().is_file() {
            let bytes = std::fs::read(entry.path()).unwrap();
            let hay = String::from_utf8_lossy(&bytes);
            assert!(
                !hay.contains("sk-second-value") && !hay.contains("sk-canary"),
                "{:?}",
                entry.path()
            );
        }
    }
}

#[tokio::test]
async fn placeholders_resolve_only_for_allowed_bots_and_never_leak() {
    let db = Db::open(&temp_dir("secret-placeholder")).unwrap();
    let (vault, _) = memory_vault();
    let allowed = make_bot(&db, "甲").await;
    let other = make_bot(&db, "乙").await;
    vault
        .add_secret(
            &db,
            command_key("github", "GITHUB_TOKEN", CANARY, vec![allowed]),
        )
        .await
        .unwrap();
    let using = |bot_id| super::Use {
        bot_id,
        purpose: "gh pr list",
        approved_by: "user",
    };
    let text = "curl -H 'Authorization: {{secret:github}}' x && echo {{secret:github}}";
    let ok = vault
        .resolve_command(&db, text, &["github".to_owned()], using(allowed))
        .await
        .unwrap();
    // the value is never in the command line, only in the command's environment
    assert!(!ok.command.contains(CANARY));
    assert_eq!(ok.command.matches("${ANYBOT_SECRET_1}").count(), 2);
    assert_eq!(ok.display, text);
    assert_eq!(ok.used, vec!["github".to_owned()]);
    assert_eq!(
        ok.env,
        vec![
            ("ANYBOT_SECRET_1".to_owned(), CANARY.to_owned()),
            ("GITHUB_TOKEN".to_owned(), CANARY.to_owned())
        ]
    );
    assert!(!format!("{ok:?}").contains("canary"));
    // What the model may see: name, variable, hint; no value anywhere.
    let hints = vault.command_keys_for(&db, allowed).await.unwrap();
    assert_eq!(hints.len(), 1);
    assert!(!format!("{hints:?}").contains("canary"));
    assert!(vault.command_keys_for(&db, other).await.unwrap().is_empty());
    // Not allowed, unknown, unclosed: refused before anything is filled in.
    assert!(
        vault
            .resolve_command(&db, text, &[], using(other))
            .await
            .is_err()
    );
    assert!(
        vault
            .resolve_command(&db, "{{secret:nope}}", &[], using(allowed))
            .await
            .is_err()
    );
    assert!(
        vault
            .resolve_command(&db, "{{secret:github", &[], using(allowed))
            .await
            .is_err()
    );
    assert_eq!(
        vault
            .resolve_command(&db, "ls", &[], using(other))
            .await
            .unwrap()
            .command,
        "ls"
    );
    // The output of the command is masked by the filter.
    let r = vault.redactor(&db).await.unwrap();
    assert!(!r.redact(&ok.command).contains("canary"));
    // NFR-sec-3: each use is in the activity log without the value, and the list shows who used it last.
    let events = db.read_since(0, 100).await.unwrap();
    let uses: Vec<_> = events
        .iter()
        .filter(|e| e.data.body.contains("\"use\""))
        .collect();
    assert_eq!(uses.len(), 2, "the placeholder and the variable");
    assert!(events.iter().all(|e| !e.data.body.contains("canary")));
    let last = vault.list_secrets(&db).await.unwrap()[0]
        .last_used
        .clone()
        .unwrap();
    assert_eq!(
        (last.by.as_str(), last.purpose.as_str()),
        ("甲", "gh pr list")
    );
}

proptest::proptest! {
    // INV-secret-2: whatever the value of a secret is, it is nowhere in the database files nor
    // in any event written when it was added or changed (the files hold it only sealed), and
    // the filter masks it.
    #[test]
    fn a_secret_value_never_reaches_the_files_or_the_events(
        first in "zq-[a-zA-Z0-9]{10,20}", second in "yw-[a-zA-Z0-9]{10,20}",
    ) {
        let result = crate::invariants_tests::run(async {
            let dir = temp_dir("secret-prop");
            let db = Db::open(&dir).map_err(crate::invariants_tests::failed)?;
            let (vault, _) = memory_vault();
            let id = vault.add_secret(&db, command_key("k", "K", &first, vec![])).await
                .map_err(crate::invariants_tests::failed)?;
            let patch = super::SecretPatch { value: Some(second.clone()), ..Default::default() };
            vault.update_secret(&db, id, patch).await.map_err(crate::invariants_tests::failed)?;
            let events = db.read_since(0, 10_000).await.map_err(crate::invariants_tests::failed)?;
            let _ = db.read(|c| Ok(c.execute_batch("PRAGMA wal_checkpoint(TRUNCATE)")?)).await;
            let mut hay = events.iter().map(|e| e.data.body.clone()).collect::<Vec<_>>().join("\n");
            for entry in std::fs::read_dir(&dir).map_err(crate::invariants_tests::failed)?.flatten() {
                if entry.path().is_file() {
                    hay.push_str(&String::from_utf8_lossy(&std::fs::read(entry.path()).unwrap_or_default()));
                }
            }
            proptest::prop_assert!(!hay.contains(&first) && !hay.contains(&second));
            let r = vault.redactor(&db).await.map_err(crate::invariants_tests::failed)?;
            let masked = r.redact(&format!("a {second} b"));
            proptest::prop_assert!(!masked.contains(&second));
            Ok(())
        });
        result?;
    }
}
