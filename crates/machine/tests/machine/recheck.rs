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
