//! A conversation with a project folder is judged from that folder (INV-work-1, 2).

use anybot_store::NewGateRule;
use anybot_tools::Closed;
use anybot_tools::test_support::{Setup as Tools, setup};
use proptest::prelude::*;
use serde_json::{Value, json};
use tokio::sync::watch;

use super::*;

fn call(s: &Tools, thread_id: i64, args: Value) -> GateCall {
    let (_, stop) = watch::channel(false);
    GateCall {
        bot_id: s.bot,
        thread_id,
        turn_id: 1,
        step: 1,
        call_id: "c".into(),
        tool: "edit_file".into(),
        category: None,
        args,
        stop,
    }
}

async fn project(s: &Tools, dir: &str) -> i64 {
    let t = s.db.create_project_thread(s.bot, dir.into()).await.unwrap();
    t.unwrap().id
}

// INV-work-1
#[tokio::test]
async fn the_work_folder_rules_follow_the_conversation() {
    let s = setup("gate-project", 1).await;
    let g = PermissionGate::new(s.db.clone(), "/h/u".into());
    let t = project(&s, "/code/app").await;
    for path in ["src/a.rs", "/code/app/src/a.rs"] {
        assert!(
            g.would_allow(&call(&s, t, json!({ "path": path }))).await,
            "{path}"
        );
    }
    let own = g.work_folder(s.bot, None).await.join("x.md");
    let own = json!({ "path": own.display().to_string() });
    assert!(g.would_allow(&call(&s, s.thread, own.clone())).await);
    // the project's conversation has nothing to do in the Bot's own folder, and the other way round
    assert!(!g.would_allow(&call(&s, t, own)).await);
    let other = json!({ "path": "/code/app/src/a.rs" });
    assert!(!g.would_allow(&call(&s, s.thread, other)).await);
    // on another machine there is no such project
    let away = call(&s, t, json!({ "path": "a.rs", "machine": "7" }));
    assert_eq!(project_thread(&away), None);
}

// INV-work-2
#[tokio::test]
async fn a_blocked_part_of_the_work_folder_is_closed_in_every_project() {
    let s = setup("gate-project-closed", 1).await;
    let g = PermissionGate::new(s.db.clone(), "/h/u".into());
    let t = project(&s, "/code/one").await;
    project(&s, "/code/two").await;
    let rule = NewGateRule {
        category: "file".into(),
        action: "*".into(),
        target: "{workdir}/secret/**".into(),
        machine: "*".into(),
        result: "block".into(),
        note: String::new(),
        enabled: true,
        hook: Default::default(),
    };
    s.db.gate_add_rule(s.bot, rule).await.unwrap();
    g.check(&call(&s, t, json!({ "path": "a.rs" }))).await;
    let mine = g.work_folder(s.bot, None).await.join("secret/**");
    let closed = g.closed(s.bot);
    for p in [
        "/code/one/secret/**",
        "/code/two/secret/**",
        &mine.to_string_lossy(),
    ] {
        assert!(closed.deny_read.iter().any(|c| c == p), "{p}: {closed:?}");
        assert!(closed.deny_write.iter().any(|c| c == p), "{p}");
        assert!(g.names(s.bot).iter().any(|(_, c)| c == p), "{p}");
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(12))]
    // INV-work-1: whatever the conversations are, the gate and the tools mean the same folder
    #[test]
    fn the_gate_and_the_tools_work_in_the_same_folder(dirs in prop::collection::vec(prop::option::of("/[a-z]{1,4}/[a-z]{1,4}"), 1..5)) {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let s = setup("gate-project-same", 1).await;
            let home = Path::new("/h/u");
            let g = PermissionGate::new(s.db.clone(), home.into());
            for dir in dirs {
                let id = match &dir {
                    Some(d) => project(&s, d).await,
                    None => s.db.create_thread(s.bot).await.unwrap().unwrap().id,
                };
                let tools = anybot_tools::paths::work_dir(&s.db, s.bot, Some(id), home).await;
                let judged = g.setup(s.bot, Some(id)).await.unwrap().work;
                assert_eq!(judged, tools);
                match dir {
                    Some(d) => assert_eq!(tools, Path::new(&d)),
                    None => assert_eq!(tools, g.work_folder(s.bot, None).await),
                }
            }
        });
    }
}
