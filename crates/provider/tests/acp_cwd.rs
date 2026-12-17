//! Where an external agent works: the folder the request names (the Bot's
//! work folder), the agent's own folder when none is named, and a restart in
//! the right place when the folder changes between turns (INV-acp-2).

use std::path::{Path, PathBuf};
use std::time::Duration;

use anybot_provider::{Acp, AcpPool, AgentSpec, Event, Message, Request, Role, Timeouts};

const FAKE: &str = env!("CARGO_BIN_EXE_fake_acp_agent");

fn base(name: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("acp-cwd")
        .join(name);
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn client(data: &Path, pool: &AcpPool) -> Acp {
    let spec = AgentSpec {
        key: "t-cwd".into(),
        name: "測試 Agent".into(),
        command: format!("{FAKE} cwd"),
        login: "fake login".into(),
        kind: "fake".into(),
    };
    let t = Timeouts {
        connect: Duration::from_secs(5),
        first_token: Duration::from_secs(10),
        idle: Duration::from_secs(10),
    };
    Acp::new(spec, data.join("agents"), pool.clone(), t)
}

async fn said(acp: &Acp, session: &str, cwd: Option<&Path>, text: &str) -> String {
    let mut r = Request::ask("default", "");
    r.messages = vec![Message::text(Role::User, text)];
    r.session = Some(session.to_owned());
    r.cwd = cwd.map(Path::to_path_buf);
    let mut rx = acp.chat(&r);
    let mut out = String::new();
    while let Some(e) = rx.recv().await {
        if let Event::TextDelta { text } = e {
            out.push_str(&text);
        }
    }
    out
}

fn field(text: &str, key: &str) -> String {
    let start = text
        .find(&format!("{key}="))
        .map_or(0, |i| i + key.len() + 1);
    text[start..]
        .split(';')
        .next()
        .unwrap_or_default()
        .to_owned()
}

fn same(a: &str, b: &Path) -> bool {
    std::fs::canonicalize(a).ok() == std::fs::canonicalize(b).ok()
}

// INV-acp-2
#[tokio::test]
async fn the_agent_works_in_the_folder_the_request_names_not_in_the_data_folder() {
    let data = base("named");
    let work = data.join("work");
    let acp = client(&data, &AcpPool::default());
    let t = said(&acp, "7", Some(&work), "hi").await;
    assert!(same(&field(&t, "cwd"), &work), "{t}");
    assert!(!field(&t, "cwd").contains("agents"), "{t}");
}

#[tokio::test]
async fn without_a_folder_the_agent_keeps_its_own_folder_under_the_data_folder() {
    let data = base("own");
    let acp = client(&data, &AcpPool::default());
    let t = said(&acp, "8", None, "hi").await;
    assert!(field(&t, "cwd").contains("agents"), "{t}");
}

#[tokio::test]
async fn a_changed_work_folder_restarts_the_session_there_and_the_talk_goes_on() {
    let data = base("moved");
    let (first, second) = (data.join("a"), data.join("b"));
    let acp = client(&data, &AcpPool::default());
    let t1 = said(&acp, "9", Some(&first), "hi").await;
    let t2 = said(&acp, "9", Some(&second), "again").await;
    assert!(same(&field(&t1, "cwd"), &first), "{t1}");
    assert!(same(&field(&t2, "cwd"), &second), "{t2}");
    assert_ne!(field(&t1, "pid"), field(&t2, "pid"));
    let t3 = said(&acp, "9", Some(&second), "once more").await;
    assert_eq!(
        field(&t2, "pid"),
        field(&t3, "pid"),
        "no restart when it is the same"
    );
}
