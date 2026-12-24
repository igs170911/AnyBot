//! A hand in front of a host that does not follow the rules, or is not the one it paired with: nothing is kept from
//! it, and a line that breaks is tried again (FR-mach-5, FR-mach-9, NFR-mach-3, NFR-mach-5).

use std::sync::Arc;
use std::time::Duration;

use anybot_machine::{
    Asker, Ended, Hand as Runner, HandRules, JoinError, Msg, Saved, SessionCheck, Timing, pair,
    pin::pinned,
};
use rustls::version::{TLS12, TLS13};
use tokio::sync::watch;

use super::support::{Certs, Hand, Then, caps, certs, hand, scripted};

fn say(m: &Msg) -> Then {
    Then::Say(vec![m.to_text()])
}

fn paired(c: &Certs) -> Msg {
    Msg::Paired {
        machine_id: 7,
        key: "the key".into(),
        root_pem: c.root_pem.clone(),
        host_name: "main".into(),
    }
}

async fn join(addr: &str, h: &Hand) -> Result<Saved, JoinError> {
    pair(addr, "123456", "nas", caps(), (&h.db, &h.vault, &h.dir)).await
}

// FR-mach-5, NFR-mach-5
#[tokio::test]
async fn pairing_with_a_host_that_breaks_the_rules_keeps_nothing() {
    let (c, other) = (certs("Host"), certs("Somebody Else"));
    let h = hand("odd-pair-hand");
    let said = |why: &str| JoinError::Other(why.to_owned());
    for (then, want) in [
        (Then::Close, said("the host closed the connection")),
        (
            Then::Say(vec!["not a message".into()]),
            said("the host sent something unreadable"),
        ),
        (say(&Msg::Beat), said("the host sent something unexpected")),
        // the authority it hands over did not sign the certificate it shows
        (say(&paired(&other)), JoinError::IdentityChanged),
    ] {
        let (addr, _heard) = scripted(&c, rustls::DEFAULT_VERSIONS, vec![then]).await;
        assert_eq!(join(&addr, &h).await.unwrap_err(), want);
        assert_eq!(Saved::load(&h.dir), None);
    }
}

// NFR-mach-5: the certificate counts the same whichever version of TLS the host speaks
#[tokio::test]
async fn an_older_tls_is_held_to_the_same_certificate() {
    for (name, version) in [("tls12", &TLS12), ("tls13", &TLS13)] {
        let c = certs("Host");
        let h = hand(&format!("odd-{name}-hand"));
        let (addr, _heard) = scripted(&c, &[version], vec![say(&paired(&c))]).await;
        let saved = join(&addr, &h).await.unwrap();
        assert_eq!(saved.root_pem, c.root_pem);
        let mine = pinned(&saved.root_pem).unwrap();
        assert!(anybot_machine::open(&addr, mine).await.is_ok(), "{name}");
        let another = pinned(&certs("Host").root_pem).unwrap();
        let e = anybot_machine::open(&addr, another).await.unwrap_err();
        assert_eq!(e, JoinError::IdentityChanged, "{name}");
    }
}

/// A hand paired with `addr` that trusts `root_pem`, running until it ends.
fn running(h: &Hand, addr: &str, root_pem: &str) -> tokio::task::JoinHandle<Ended> {
    let saved = Saved {
        host: addr.to_owned(),
        host_name: "main".into(),
        machine_id: 7,
        fingerprint: String::new(),
        root_pem: root_pem.to_owned(),
        key_secret_id: 1,
    };
    saved.save(&h.dir).unwrap();
    let timing = Timing {
        beat: Duration::from_millis(20),
        dead: Duration::from_millis(200),
        backoff_start: Duration::from_millis(10),
        backoff_max: Duration::from_millis(20),
    };
    let rules = Arc::new(HandRules::new(&h.dir, h.dir.clone()));
    let runner = Runner::new(
        (saved, "the key".into(), caps()),
        (h.db.clone(), h.dir.clone()),
        Vec::new(),
        (SessionCheck::default(), Asker::default(), rules),
        timing,
    );
    let (stop, stop_rx) = watch::channel(false);
    tokio::spawn(async move {
        let ended = runner.run(stop_rx).await;
        drop(stop);
        ended
    })
}

async fn end_of(task: tokio::task::JoinHandle<Ended>) -> Ended {
    tokio::time::timeout(Duration::from_secs(10), task)
        .await
        .unwrap()
        .unwrap()
}

// FR-mach-9, NFR-mach-3
#[tokio::test]
async fn a_hand_tries_again_until_it_is_told_that_it_was_removed() {
    let c = certs("Host");
    let ready = Msg::Ready {
        machine_id: 7,
        name: "nas".into(),
        session_key: "k".into(),
    };
    let script = vec![
        Then::Close,
        // an answer that is no answer to a hello
        say(&Msg::Beat),
        // an update this hand cannot take
        say(&Msg::Update {
            list: String::new(),
            sig: String::new(),
            size: 1,
        }),
        // taken in, and then nothing more is heard
        say(&ready),
        Then::Say(vec![
            ready.to_text(),
            "not a message".into(),
            Msg::Removed.to_text(),
        ]),
    ];
    let h = hand("odd-run-hand");
    let (addr, mut heard) = scripted(&c, rustls::DEFAULT_VERSIONS, script).await;
    let ended = end_of(running(&h, &addr, &c.root_pem)).await;
    assert_eq!(ended, Ended::Fatal(JoinError::Removed));
    for _ in 0..5 {
        let first = heard.recv().await.flatten();
        assert!(matches!(first, Some(Msg::Hello { key, .. }) if key == "the key"));
    }
    assert!(heard.try_recv().is_err(), "it does not come back");
    assert_eq!(Saved::load(&h.dir), None, "the pairing is forgotten");
}

// FR-mach-9, NFR-mach-5
#[tokio::test]
async fn a_hand_stops_for_good_when_the_host_is_another_one_or_no_longer_knows_it() {
    let c = certs("Host");
    let no = say(&Msg::Rejected {
        reason: "unknown_key".into(),
        host_version: "1".into(),
    });
    let (addr, _heard) = scripted(&c, rustls::DEFAULT_VERSIONS, vec![no]).await;
    let h = hand("odd-unknown-hand");
    let ended = end_of(running(&h, &addr, &c.root_pem)).await;
    assert_eq!(ended, Ended::Fatal(JoinError::Removed));
    assert_eq!(Saved::load(&h.dir), None);

    // another authority: the pairing stays, for the person to decide
    let h = hand("odd-another-hand");
    let ended = end_of(running(&h, &addr, &certs("Host").root_pem)).await;
    assert_eq!(ended, Ended::Fatal(JoinError::IdentityChanged));
    assert!(Saved::load(&h.dir).is_some());

    // what was kept of the pairing is broken
    let ended = end_of(running(&h, &addr, "not a certificate")).await;
    assert!(
        matches!(&ended, Ended::Fatal(JoinError::Other(why)) if why.contains("no certificate")),
        "{ended:?}"
    );
}
