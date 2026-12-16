//! What an external agent reports of a file it changed itself: the loop is
//! told which file, whether it is new, and what changed, only for an `edit`
//! call that completed.

use std::path::{Path, PathBuf};
use std::time::Duration;

use anybot_provider::{
    Acp, AcpPool, AgentSpec, Event, FileEdit, HostCall, HostLink, Request, Timeouts,
};

const FAKE: &str = env!("CARGO_BIN_EXE_fake_acp_agent");

fn dir(name: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("acp-edit")
        .join(name);
    let _ = std::fs::remove_dir_all(&d);
    let _ = std::fs::create_dir_all(&d);
    d
}

/// One turn asking the fake agent to do `spec` (`KIND|PATH|NEW`); `allow`
/// answers its permission question. Returns what it reported as settled.
async fn settled(
    name: &str,
    spec: &str,
    status: &str,
    allow: bool,
) -> Vec<(bool, Option<FileEdit>)> {
    let spec_of = AgentSpec {
        key: format!("e-{name}"),
        name: "Fake".into(),
        command: format!("{FAKE} edittool"),
        login: "fake login".into(),
        kind: "fake".into(),
    };
    let t = Timeouts {
        connect: Duration::from_secs(5),
        first_token: Duration::from_secs(10),
        idle: Duration::from_secs(10),
    };
    let acp = Acp::new(spec_of, dir(&format!("{name}-home")), AcpPool::default(), t);
    let (link, mut calls) = HostLink::new();
    let mut r = Request::ask("default", format!("edit:{spec}\nstatus:{status}"));
    r.host = Some(link);
    let mut rx = acp.chat(&r);
    let mut out = Vec::new();
    loop {
        tokio::select! {
            Some(call) = calls.recv() => match call {
                HostCall::Permission { reply, .. } => { let _ = reply.send(allow); }
                HostCall::Settled { ok, edit, .. } => out.push((ok, edit)),
                _ => {}
            },
            e = rx.recv() => match e {
                Some(Event::Done { .. }) | None => break,
                Some(_) => {}
            },
        }
    }
    while let Ok(call) = calls.try_recv() {
        if let HostCall::Settled { ok, edit, .. } = call {
            out.push((ok, edit));
        }
    }
    out
}

#[tokio::test]
async fn a_new_file_is_reported_with_its_path_and_text() {
    let file = dir("new").join("a.md");
    let got = settled(
        "new",
        &format!("edit|{}|hello", file.display()),
        "completed",
        true,
    )
    .await;
    assert_eq!(
        got,
        vec![(
            true,
            Some(FileEdit {
                path: file.display().to_string(),
                created: true,
                change: Some((String::new(), "hello".into())),
            })
        )]
    );
    assert_eq!(std::fs::read_to_string(&file).unwrap_or_default(), "hello");
}

#[tokio::test]
async fn a_changed_file_is_not_new_and_has_both_texts() {
    let file = dir("old").join("a.md");
    std::fs::write(&file, "before").unwrap();
    let got = settled(
        "old",
        &format!("edit|{}|after", file.display()),
        "completed",
        true,
    )
    .await;
    let edit = got
        .first()
        .and_then(|(_, e)| e.clone())
        .unwrap_or(FileEdit {
            path: String::new(),
            created: true,
            change: None,
        });
    assert!(!edit.created);
    assert_eq!(edit.change, Some(("before".into(), "after".into())));
}

#[tokio::test]
async fn a_failed_edit_reports_no_file() {
    let file = dir("failed").join("a.md");
    let got = settled(
        "failed",
        &format!("edit|{}|x", file.display()),
        "failed",
        true,
    )
    .await;
    assert_eq!(got, vec![(false, None)]);
    assert!(!file.exists());
}

#[tokio::test]
async fn other_kinds_report_no_file() {
    let file = dir("kinds").join("a.md");
    for kind in ["execute", "read", "delete", "move"] {
        let got = settled(
            &format!("kind-{kind}"),
            &format!("{kind}|{}|x", file.display()),
            "completed",
            true,
        )
        .await;
        assert_eq!(got, vec![(true, None)], "{kind}");
    }
}

#[tokio::test]
async fn a_refused_edit_is_not_reported_done() {
    let file = dir("refused").join("a.md");
    let got = settled(
        "refused",
        &format!("edit|{}|x", file.display()),
        "completed",
        false,
    )
    .await;
    assert!(got.is_empty());
    assert!(!file.exists());
}
