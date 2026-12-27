//! Pictures and the agent's own `/` commands, against a fake agent program.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use anybot_provider::{Acp, AcpPool, AgentSpec, Event, Message, Part, Request, Role, Timeouts};

fn client(words: &str, pool: &AcpPool) -> (Acp, PathBuf) {
    // a folder of its own: the tests run at the same time, and one must not take away the folder another works in
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let nth = NEXT.fetch_add(1, Ordering::Relaxed);
    let name = format!("{}-{nth}", words.replace(' ', "-"));
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("acp-commands")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    let spec = AgentSpec {
        key: "t".into(),
        name: "測試 Agent".into(),
        command: format!("{} {words}", env!("CARGO_BIN_EXE_fake_acp_agent")),
        login: "fake login".into(),
        kind: "fake".into(),
    };
    let wait = Duration::from_secs(10);
    let t = Timeouts {
        connect: wait,
        first_token: wait,
        idle: wait,
    };
    (Acp::new(spec, dir.clone(), pool.clone(), t), dir)
}

/// The person says `text` (with a picture) after `earlier`; what the agent got.
async fn say(acp: &Acp, earlier: &[Message], text: &str, picture: bool) -> String {
    let mut r = Request::ask("default", "");
    r.session = Some("c1".into());
    r.command = text.starts_with('/').then(|| text.to_owned());
    let mut content = vec![Part::Text(text.into())];
    if picture {
        content.push(Part::Image {
            name: "broken.png".into(),
            mime: "image/png".into(),
            data: vec![1; 30],
        });
    }
    let role = Role::User;
    r.messages = [earlier, &[Message { role, content }]].concat();
    let (mut rx, mut out) = (acp.chat(&r), String::new());
    while let Some(e) = rx.recv().await {
        if let Event::TextDelta { text } = e {
            out.push_str(&text);
        }
    }
    // an answer without it is compared as it is: the test then shows what came instead
    let sent = out.split_once("prompt=").map(|(_, p)| p.to_owned());
    sent.unwrap_or(out)
}

#[tokio::test]
async fn a_picture_reaches_an_agent_that_takes_them() {
    let pool = AcpPool::default();
    let (sees, _) = client("echo images", &pool);
    assert_eq!(
        say(&sees, &[], "修好這個畫面", true).await,
        "修好這個畫面\n<image/png 40>"
    );
    pool.close_all().await;
    let (blind, _) = client("echo", &pool);
    let got = say(&blind, &[], "修好這個畫面", true).await;
    assert!(got.contains("「broken.png」沒有送給模型"), "{got}");
    pool.close_all().await;
}

// INV-acp-3
#[tokio::test]
async fn a_command_the_agent_offers_is_run_and_the_instructions_come_with_the_next_words() {
    let pool = AcpPool::default();
    let (acp, _) = client("echo commands", &pool);
    let mut talk = vec![Message::text(Role::System, "你是小幫手")];
    // the very first prompt of the session, before the agent was told anything
    assert_eq!(say(&acp, &talk, "/init now", false).await, "/init now");
    talk.push(Message::text(Role::User, "/init now"));
    talk.push(Message::text(Role::Assistant, "寫好了"));
    let next = say(&acp, &talk, "謝謝", false).await;
    assert!(next.contains("你是小幫手") && next.contains("助手：寫好了") && next.ends_with("謝謝"));
    // neither one that opens the agent, nor one it does not have, is a command to it
    for text in ["/plugin install x", "/nothing"] {
        let got = say(&acp, &talk, text, false).await;
        assert!(!got.starts_with('/') && got.ends_with(text), "{got}");
    }
    pool.close_all().await;
}

#[tokio::test]
async fn the_menu_knows_the_commands_before_the_first_message() {
    let pool = AcpPool::default();
    let (acp, dir) = client("echo commands", &pool);
    let names = |list: Vec<anybot_provider::AgentCommand>| {
        list.into_iter().map(|c| c.name).collect::<Vec<_>>()
    };
    let want = ["init", "security-review", "review"];
    assert_eq!(names(acp.commands(&dir).await), want);
    assert!(pool.is_empty(), "the program that was asked is ended");
    // remembered: another client of the same service need not start it again
    let (gone, _) = client("crash", &pool);
    assert_eq!(names(gone.commands(&dir).await), want);
}
