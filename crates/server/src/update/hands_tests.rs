//! Tests of where hands get the host's version and how a hand takes it (FR-set-27).

use anybot_machine::{SelfUpdate, UpdateSource, update_frame};
use anybot_store::Target;
use anybot_update::CURRENT;
use anybot_update::test_support::FakeServer;
use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::mpsc;

use super::{HandSource, HandUpdate};
use crate::test_support::temp_db;

fn program(version: &str) -> Vec<u8> {
    format!("#!/bin/sh\n[ \"$1\" = __anybot_version ] && echo {version}\n").into_bytes()
}

// FR-set-27
#[tokio::test]
async fn the_host_gives_its_own_version_and_not_another() {
    let db = temp_db("hand-source");
    let srv = FakeServer::start().await.unwrap();
    db.set_setting("update.source", Target::System, json!(srv.base), "t")
        .await
        .unwrap();
    let src = HandSource { db: db.clone() };
    srv.publish("9.9.9", &[("linux", "aarch64", b"arm")]);
    let r = src.program_for("linux", "aarch64").await;
    assert!(r.unwrap_err().contains("not this host's"));
    srv.publish(CURRENT, &[("linux", "aarch64", b"arm program")]);
    let f = src.program_for("linux", "aarch64").await.unwrap();
    assert_eq!(std::fs::read(&f.path).unwrap(), b"arm program");
    assert_eq!(f.size, 11);
    // kept beside it: the next hand does not need the source
    db.set_setting("update.source", Target::System, json!(""), "t")
        .await
        .unwrap();
    assert!(src.program_for("linux", "aarch64").await.is_ok());
    assert!(src.program_for("plan9", "mips").await.is_err());
}

async fn send(pieces: &[&[u8]]) -> mpsc::Receiver<Vec<u8>> {
    let (tx, rx) = mpsc::channel(16);
    for p in pieces {
        tx.send(update_frame(p)).await.unwrap();
    }
    rx
}

// FR-set-27
#[tokio::test]
async fn a_hand_checks_the_list_and_the_program_before_it_puts_it_in_place() {
    let db = temp_db("hand-take");
    let dir = db.data_dir();
    let exe = dir.join("anybot");
    std::fs::write(&exe, "old").unwrap();
    let u = HandUpdate {
        dir: dir.clone(),
        exe: exe.clone(),
        host_name: "main".into(),
    };
    let srv = FakeServer::start().await.unwrap();
    let new = program("9.9.9");
    let (os, arch) = anybot_update::platform();
    srv.publish("9.9.9", &[(os, arch, &new)]);
    let list = String::from_utf8(raw_get(&srv, "/latest.json").await).unwrap();
    let sig = String::from_utf8(raw_get(&srv, "/latest.json.sig").await).unwrap();
    let size = new.len() as u64;
    // changed bytes: refused, the program stays
    let mut bad = send(&[b"#!/bin/sh\nevil", &new[14..]]).await;
    let r = u.apply(list.clone(), sig.clone(), size, &mut bad).await;
    assert!(r.unwrap_err().contains("not the one"));
    assert_eq!(std::fs::read_to_string(&exe).unwrap(), "old");
    // a list not signed by AnyBot: refused
    let mut rx = send(&[&new]).await;
    let r = u.apply(list.clone(), "00".repeat(64), size, &mut rx).await;
    assert!(r.unwrap_err().contains("not signed"));
    // the real thing, in two pieces
    let mut good = send(&[&new[..10], &new[10..]]).await;
    assert_eq!(u.apply(list, sig, size, &mut good).await.unwrap(), "9.9.9");
    assert_eq!(std::fs::read(&exe).unwrap(), new);
}

async fn raw_get(srv: &FakeServer, path: &str) -> Vec<u8> {
    let url = format!("{}{path}", srv.base);
    let mut s = tokio::net::TcpStream::connect(
        url.trim_start_matches("http://").split('/').next().unwrap(),
    )
    .await
    .unwrap();
    s.write_all(format!("GET {path} HTTP/1.1\r\nHost: x\r\n\r\n").as_bytes())
        .await
        .unwrap();
    let mut all = Vec::new();
    s.read_to_end(&mut all).await.unwrap();
    let at = all.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    all[at + 4..].to_vec()
}
