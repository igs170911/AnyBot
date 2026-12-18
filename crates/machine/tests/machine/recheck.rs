//! Asking a hand to check again what it can do (FR-scr-24).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use anybot_machine::{Caps, Rechecker, ScreenState, Timing};
use anybot_tools::BoxFuture;

use super::support::{caps, connected_checking};

/// A hand whose screen tool gets ready the second time it is asked.
struct Second(AtomicBool);

impl Rechecker for Second {
    fn recheck(&self) -> BoxFuture<'_, Caps> {
        Box::pin(async move {
            let ready = self.0.swap(true, Ordering::SeqCst);
            caps().with_screen_state(Some(ScreenState {
                ready,
                code: if ready {
                    String::new()
                } else {
                    "download_failed".into()
                },
                params: serde_json::Value::Null,
            }))
        })
    }
}

// FR-scr-24
#[tokio::test]
async fn the_host_asks_a_hand_to_try_again_and_keeps_what_it_says() {
    let c = connected_checking(
        "recheck",
        Timing::default(),
        (None, Some(Arc::new(Second(AtomicBool::new(false))))),
        |_, _, _| Vec::new(),
    )
    .await;
    let first = c.rig.hub.recheck(c.machine).await.unwrap();
    assert_eq!(
        first.screen_state.map(|s| s.code),
        Some("download_failed".to_owned())
    );
    let kept = c.rig.db.get_machine(c.machine).await.unwrap().unwrap();
    assert!(kept.caps_json.contains("download_failed"));
    let second = c.rig.hub.recheck(c.machine).await.unwrap();
    assert!(second.screen_state.is_some_and(|s| s.ready));
    assert!(
        c.rig
            .db
            .get_machine(c.machine)
            .await
            .unwrap()
            .unwrap()
            .caps_json
            .contains(r#""ready":true"#)
    );
}

#[tokio::test]
async fn a_hand_that_is_not_there_cannot_be_asked() {
    let c = connected_checking("recheck-off", Timing::default(), (None, None), |_, _, _| {
        Vec::new()
    })
    .await;
    assert!(c.rig.hub.recheck(9999).await.is_err());
    // a hand with nothing to check answers with what it reported
    let same = c.rig.hub.recheck(c.machine).await.unwrap();
    assert_eq!(same.screen_state, None);
}

struct ReadyAfterDelay;

impl Rechecker for ReadyAfterDelay {
    fn recheck(&self) -> BoxFuture<'_, Caps> {
        Box::pin(async move {
            tokio::time::sleep(std::time::Duration::from_millis(80)).await;
            Caps::here(true, false, true).with_screen_state(Some(ScreenState {
                ready: true,
                code: String::new(),
                params: serde_json::Value::Null,
            }))
        })
    }
}

#[tokio::test]
async fn a_hand_with_not_checked_screen_warms_up_automatically_on_connect() {
    let setup = anybot_tools::test_support::setup("machine-recheck-warmup", 0).await;
    setup.db.ensure_host_name("main".into()).await.unwrap();
    let certs = super::support::certs("Test Root");
    let rig = super::support::rig_with(setup.db.clone(), &certs, Timing::default()).await;
    let hand = super::support::hand("recheck-warmup-hand");
    rig.db.open_pair_code("654321").await.unwrap();
    let initial = Caps::here(true, false, true).with_screen_state(Some(ScreenState {
        ready: false,
        code: "not_checked".into(),
        params: serde_json::Value::Null,
    }));
    let saved = anybot_machine::pair(
        &rig.addr,
        "654321",
        "nas",
        initial.clone(),
        (&hand.db, &hand.vault, &hand.dir),
    )
    .await
    .unwrap();
    let key = hand
        .vault
        .reveal_for_request(&hand.db, saved.key_secret_id)
        .await
        .unwrap()
        .unwrap();
    let id = saved.machine_id;
    let runner = anybot_machine::Hand::new(
        (saved, key, initial),
        (hand.db.clone(), hand.dir.clone()),
        Vec::new(),
        (
            anybot_machine::SessionCheck::default(),
            anybot_machine::Asker::default(),
            Arc::new(anybot_machine::HandRules::new(
                &hand.dir,
                std::env::home_dir().unwrap_or_default(),
            )),
        ),
        Timing::default(),
    )
    .with_rechecker(Arc::new(ReadyAfterDelay));
    let (stop, stop_rx) = tokio::sync::watch::channel(false);
    let task = tokio::spawn(async move { runner.run(stop_rx).await });
    // Without any manual recheck call, the host warms up the hand in the background.
    let mut ready = false;
    for _ in 0..40 {
        if rig
            .db
            .get_machine(id)
            .await
            .unwrap()
            .is_some_and(|m| m.caps_json.contains(r#""ready":true"#))
        {
            ready = true;
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    let _ = stop.send(true);
    let _ = task.await;
    rig.shut();
    assert!(
        ready,
        "expected hand with not_checked screen_state to auto-recheck on connect"
    );
}
