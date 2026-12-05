//! Pairing, the handshake and the heartbeat, with a real hand and a real host on this computer.

use std::time::Duration;

use anybot_machine::{
    Caps, JoinError, Msg, PROTOCOL, Saved, Timing, next_msg, open, pair, pin::pinned,
};
use anybot_store::{Db, hash_text};

use super::support::{Hand, certs, dir, hand, rig, rig_with};

fn caps() -> Caps {
    Caps::here(false, false, true)
}

async fn join(rig: &super::support::Rig, h: &Hand, code: &str) -> Result<Saved, JoinError> {
    pair(&rig.addr, code, "nas", caps(), (&h.db, &h.vault, &h.dir)).await
}

// FR-mach-4, FR-mach-5, FR-sec-3, NFR-mach-4
#[tokio::test]
async fn a_code_pairs_once_and_the_key_is_kept_as_a_secret() {
    let rig = rig("pair-once", Timing::default()).await;
    let h = hand("pair-once-hand");
    rig.db.open_pair_code("123456").await.unwrap();
    assert_eq!(
        join(&rig, &h, "111111").await.unwrap_err(),
        JoinError::CodeRefused
    );
    let saved = join(&rig, &h, "123456").await.unwrap();
    assert!(saved.machine_id > 1);
    assert_eq!(Saved::load(&h.dir), Some(saved.clone()));
    // the host keeps the hash of the key, the hand keeps the key in its vault
    let key = h
        .vault
        .reveal_for_request(&h.db, saved.key_secret_id)
        .await
        .unwrap()
        .unwrap();
    let m = rig.db.get_machine(saved.machine_id).await.unwrap().unwrap();
    assert_eq!(m.name, "nas");
    assert_eq!(
        rig.db
            .machine_by_key(&hash_text(&key))
            .await
            .unwrap()
            .unwrap()
            .id,
        m.id
    );
    assert!(
        !std::fs::read_to_string(h.dir.join("hand.json"))
            .unwrap()
            .contains(&key)
    );
    // used: the same code does not pair again
    assert_eq!(
        join(&rig, &h, "123456").await.unwrap_err(),
        JoinError::CodeRefused
    );
}

// NFR-mach-4
#[tokio::test]
async fn five_wrong_guesses_burn_the_code() {
    let rig = rig("pair-burn", Timing::default()).await;
    let h = hand("pair-burn-hand");
    rig.db.open_pair_code("222222").await.unwrap();
    for _ in 0..5 {
        assert_eq!(
            join(&rig, &h, "000000").await.unwrap_err(),
            JoinError::CodeRefused
        );
    }
    assert_eq!(
        join(&rig, &h, "222222").await.unwrap_err(),
        JoinError::CodeRefused
    );
}

// NFR-mach-5
#[tokio::test]
async fn a_hand_refuses_a_host_with_another_certificate() {
    let rig = rig("pair-cert", Timing::default()).await;
    let h = hand("pair-cert-hand");
    rig.db.open_pair_code("333333").await.unwrap();
    let saved = join(&rig, &h, "333333").await.unwrap();
    // the same authority is trusted ...
    assert!(
        open(&rig.addr, pinned(&saved.root_pem).unwrap())
            .await
            .is_ok()
    );
    // ... another host on the same address is not
    let other = rig_with(
        Db::open(&dir("pair-cert-other")).unwrap(),
        &certs("Other"),
        Timing::default(),
    )
    .await;
    let err = open(&other.addr, pinned(&saved.root_pem).unwrap())
        .await
        .unwrap_err();
    assert_eq!(err, JoinError::IdentityChanged);
}

// FR-mach-10
#[tokio::test]
async fn an_incompatible_version_is_refused_and_marked_for_update() {
    let rig = rig("pair-update", Timing::default()).await;
    let h = hand("pair-update-hand");
    rig.db.open_pair_code("444444").await.unwrap();
    let saved = join(&rig, &h, "444444").await.unwrap();
    let key = h
        .vault
        .reveal_for_request(&h.db, saved.key_secret_id)
        .await
        .unwrap()
        .unwrap();
    let mut old = caps();
    old.protocol = PROTOCOL + 1;
    let mut link = open(&rig.addr, pinned(&saved.root_pem).unwrap())
        .await
        .unwrap();
    assert!(
        link.send(&Msg::Hello {
            key,
            caps: old.clone()
        })
        .await
    );
    assert!(
        matches!(next_msg(&mut link).await.unwrap(), Msg::Rejected { reason, .. } if reason == "update")
    );
    assert!(
        rig.db
            .get_machine(saved.machine_id)
            .await
            .unwrap()
            .unwrap()
            .needs_update
    );
    // a new hand that is too old cannot pair either
    rig.db.open_pair_code("555555").await.unwrap();
    let err = pair(&rig.addr, "555555", "x", old, (&h.db, &h.vault, &h.dir))
        .await
        .unwrap_err();
    assert!(matches!(err, JoinError::Update { .. }));
}

// FR-mach-6, FR-mach-7, FR-mach-9, NFR-mach-4
#[tokio::test]
async fn a_paired_hand_connects_beats_and_is_cut_off_when_removed() {
    let timing = Timing {
        beat: Duration::from_millis(100),
        dead: Duration::from_millis(400),
        ..Timing::default()
    };
    let rig = rig("pair-live", timing).await;
    let h = hand("pair-live-hand");
    rig.db.open_pair_code("666666").await.unwrap();
    let saved = join(&rig, &h, "666666").await.unwrap();
    let key = h
        .vault
        .reveal_for_request(&h.db, saved.key_secret_id)
        .await
        .unwrap()
        .unwrap();
    let cfg = || pinned(&saved.root_pem).unwrap();

    // a key the host does not know
    let mut bad = open(&rig.addr, cfg()).await.unwrap();
    bad.send(&Msg::Hello {
        key: "nope".into(),
        caps: caps(),
    })
    .await;
    assert!(
        matches!(next_msg(&mut bad).await.unwrap(), Msg::Rejected { reason, .. } if reason == "unknown_key")
    );

    let mut link = open(&rig.addr, cfg()).await.unwrap();
    link.send(&Msg::Hello {
        key: key.clone(),
        caps: caps(),
    })
    .await;
    let ready = next_msg(&mut link).await.unwrap();
    assert!(matches!(ready, Msg::Ready { machine_id, .. } if machine_id == saved.machine_id));
    assert!(rig.hub.is_online(saved.machine_id));
    assert_eq!(rig.hub.caps_of(saved.machine_id), Some(caps()));
    let stored = rig.db.get_machine(saved.machine_id).await.unwrap().unwrap();
    assert_eq!(Caps::from_json(&stored.caps_json), Some(caps()));
    // the host says which bots there are (#554), then beats; the hand's beats keep it online past `dead`
    let mut first = next_msg(&mut link).await.unwrap();
    if matches!(first, Msg::Bots { .. }) {
        first = next_msg(&mut link).await.unwrap();
    }
    assert_eq!(first, Msg::Beat);
    for _ in 0..8 {
        tokio::time::sleep(Duration::from_millis(100)).await;
        link.send(&Msg::Beat).await;
    }
    assert!(rig.hub.is_online(saved.machine_id));
    // removed: the key is dead, the hand is told, the connection ends
    assert!(rig.db.remove_machine(saved.machine_id).await.unwrap());
    rig.hub.remove(saved.machine_id);
    loop {
        match next_msg(&mut link).await {
            Ok(Msg::Removed) => break,
            Ok(_) => {}
            Err(e) => panic!("expected Removed: {e}"),
        }
    }
    assert!(!rig.hub.is_online(saved.machine_id));
    let mut again = open(&rig.addr, cfg()).await.unwrap();
    again.send(&Msg::Hello { key, caps: caps() }).await;
    assert!(matches!(
        next_msg(&mut again).await.unwrap(),
        Msg::Rejected { .. }
    ));
}

// FR-mach-7
#[tokio::test]
async fn a_hand_that_stops_beating_goes_offline() {
    let timing = Timing {
        beat: Duration::from_millis(100),
        dead: Duration::from_millis(400),
        ..Timing::default()
    };
    let rig = rig("pair-silent", timing).await;
    let h = hand("pair-silent-hand");
    rig.db.open_pair_code("777777").await.unwrap();
    let saved = join(&rig, &h, "777777").await.unwrap();
    let key = h
        .vault
        .reveal_for_request(&h.db, saved.key_secret_id)
        .await
        .unwrap()
        .unwrap();
    let mut link = open(&rig.addr, pinned(&saved.root_pem).unwrap())
        .await
        .unwrap();
    link.send(&Msg::Hello { key, caps: caps() }).await;
    next_msg(&mut link).await.unwrap();
    assert!(rig.hub.is_online(saved.machine_id));
    tokio::time::sleep(Duration::from_millis(700)).await;
    assert!(!rig.hub.is_online(saved.machine_id));
}
