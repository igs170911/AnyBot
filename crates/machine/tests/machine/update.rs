//! Hands following the host's version (FR-set-27), over real TLS and WebSocket on this computer.

use std::sync::{Arc, Mutex};

use anybot_machine::{
    Asker, Caps, Ended, Hand as Runner, HandRules, PROTOCOL, SelfUpdate, SessionCheck, Timing,
    UpdateFile, UpdateSource, pair, parse_update_piece,
};
use anybot_tools::BoxFuture;
use tokio::sync::{mpsc, watch};

use super::support::{Rig, caps, certs, dir, hand, ok, rig_with};

const PROGRAM: &[u8] = b"the host's version, for this hand";

/// The host's side: one program for every system.
struct Source(std::path::PathBuf);

impl UpdateSource for Source {
    fn program_for<'a>(
        &'a self,
        _os: &'a str,
        _arch: &'a str,
    ) -> BoxFuture<'a, Result<UpdateFile, String>> {
        Box::pin(async move {
            Ok(UpdateFile {
                list: "LIST".into(),
                sig: "SIG".into(),
                path: self.0.clone(),
                size: PROGRAM.len() as u64,
            })
        })
    }
}

/// The hand's side: keeps what came, says yes when told to.
struct Taker {
    good: bool,
    got: Mutex<Vec<u8>>,
}

impl SelfUpdate for Taker {
    fn apply<'a>(
        &'a self,
        list: String,
        sig: String,
        size: u64,
        pieces: &'a mut mpsc::Receiver<Vec<u8>>,
    ) -> BoxFuture<'a, Result<String, String>> {
        Box::pin(async move {
            assert_eq!((list.as_str(), sig.as_str()), ("LIST", "SIG"));
            let mut got = Vec::new();
            while (got.len() as u64) < size {
                let frame = pieces.recv().await.ok_or("ended")?;
                got.extend_from_slice(parse_update_piece(&frame).ok_or("not a piece")?);
            }
            *self.got.lock().map_err(|_| "lock")? = got;
            if self.good {
                Ok("9.9.9".into())
            } else {
                Err("bad checksum".into())
            }
        })
    }
}

/// A host with an update for its hands, and a paired hand that says it speaks `protocol`.
async fn paired(
    name: &str,
    protocol: u32,
    taker: Arc<Taker>,
) -> (Rig, i64, tokio::task::JoinHandle<Ended>) {
    let db = ok(anybot_store::Db::open(&dir(name)), "open");
    ok(db.ensure_host_name("main".into()).await, "host name");
    let rig = rig_with(db, &certs("Test Root"), Timing::default()).await;
    let program = dir(&format!("{name}-program")).join("anybot");
    ok(
        std::fs::create_dir_all(program.parent().unwrap_or(&program)),
        "dir",
    );
    ok(std::fs::write(&program, PROGRAM), "program");
    rig.hub.set_update_source(Arc::new(Source(program)));
    let h = hand(&format!("{name}-hand"));
    ok(rig.db.open_pair_code("123456").await, "code");
    let saved = ok(
        pair(
            &rig.addr,
            "123456",
            "nas",
            caps(),
            (&h.db, &h.vault, &h.dir),
        )
        .await,
        "pair",
    );
    let key = ok(
        h.vault.reveal_for_request(&h.db, saved.key_secret_id).await,
        "key",
    )
    .unwrap_or_default();
    let machine = saved.machine_id;
    let mine = Caps { protocol, ..caps() };
    let rules = Arc::new(HandRules::new(&h.dir, h.dir.clone()));
    let runner = Runner::new(
        (saved, key, mine),
        (h.db.clone(), h.dir.clone()),
        Vec::new(),
        (SessionCheck::default(), Asker::default(), rules),
        Timing::default(),
    )
    .with_self_update(taker);
    let (stop, stop_rx) = watch::channel(false);
    let task = tokio::spawn(async move {
        let ended = runner.run(stop_rx).await;
        drop(stop);
        ended
    });
    (rig, machine, task)
}

async fn online(rig: &Rig, id: i64) {
    for _ in 0..100 {
        if rig.hub.is_online(id) {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    unreachable!("the hand never came online");
}

// FR-set-27
#[tokio::test]
async fn a_connected_hand_asked_to_update_gets_the_program_and_starts_again() {
    let taker = Arc::new(Taker {
        good: true,
        got: Mutex::default(),
    });
    let (rig, id, task) = paired("update-hand", PROTOCOL, taker.clone()).await;
    online(&rig, id).await;
    let kept = rig.db.get_machine(id).await.unwrap().unwrap();
    assert!(kept.caps_json.contains(r#""updates":true"#));
    rig.hub.want_update(&[id]);
    let ended = tokio::time::timeout(std::time::Duration::from_secs(20), task).await;
    assert_eq!(ended.unwrap().unwrap(), Ended::Updated("9.9.9".into()));
    assert_eq!(*taker.got.lock().unwrap(), PROGRAM);
    assert!(!rig.hub.update_wanted(id));
}

// FR-set-27, NFR-sys-20
#[tokio::test]
async fn a_hand_too_old_to_be_let_in_can_still_update() {
    let taker = Arc::new(Taker {
        good: true,
        got: Mutex::default(),
    });
    let (rig, id, task) = paired("update-old", PROTOCOL + 1, taker.clone()).await;
    // not let in: it stops and says it needs an update
    let ended = tokio::time::timeout(std::time::Duration::from_secs(20), task).await;
    assert!(matches!(ended.unwrap().unwrap(), Ended::Fatal(_)));
    assert!(rig.db.get_machine(id).await.unwrap().unwrap().needs_update);
    // run again (as its service would) after the person asked: the hello gets the program instead
    let taker2 = Arc::new(Taker {
        good: true,
        got: Mutex::default(),
    });
    let (rig2, id2, task2) = paired("update-old2", PROTOCOL + 1, taker2.clone()).await;
    rig2.hub.want_update(&[id2]);
    let ended = tokio::time::timeout(std::time::Duration::from_secs(20), task2).await;
    assert_eq!(ended.unwrap().unwrap(), Ended::Updated("9.9.9".into()));
    assert_eq!(*taker2.got.lock().unwrap(), PROGRAM);
}

// FR-set-27
#[tokio::test]
async fn a_hand_that_refuses_the_program_comes_back_as_it_was() {
    let taker = Arc::new(Taker {
        good: false,
        got: Mutex::default(),
    });
    let (rig, id, task) = paired("update-refused", PROTOCOL, taker.clone()).await;
    online(&rig, id).await;
    rig.hub.want_update(&[id]);
    for _ in 0..100 {
        if !taker.got.lock().unwrap().is_empty() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    assert_eq!(*taker.got.lock().unwrap(), PROGRAM);
    // one try per ask: it connects again as it was
    assert!(!rig.hub.update_wanted(id));
    tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
    online(&rig, id).await;
    assert!(!task.is_finished());
}
