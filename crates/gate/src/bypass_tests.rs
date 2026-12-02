//! Ways around a 「block」 rule on `~/.ssh` and around AnyBot's own folder
//! (FR-files-20, FR-gate-10, NFR-bot-3, NFR-gate-4): each must be blocked, in
//! a real folder tree with real links.

use std::path::{Path, PathBuf};

use anybot_store::Target;
use serde_json::{Value, json};
use tokio::sync::watch;

use super::*;
use anybot_tools::test_support::setup;

struct Tree {
    gate: PermissionGate,
    s: anybot_tools::test_support::Setup,
    home: PathBuf,
    work: PathBuf,
}

/// A home with `.ssh`, a work folder with links into it, and the template's rules.
async fn tree(name: &str) -> Tree {
    let s = setup(name, 1).await;
    let root = s.db.path().parent().unwrap().with_extension("tree");
    let _ = std::fs::remove_dir_all(&root);
    let home = root.join("home");
    let work = home.join("AnyBot/B");
    std::fs::create_dir_all(home.join(".ssh")).unwrap();
    std::fs::create_dir_all(work.join("a")).unwrap();
    std::fs::write(home.join(".ssh/id_rsa"), "KEY").unwrap();
    let (home, work) = (home.canonicalize().unwrap(), work.canonicalize().unwrap());
    std::os::unix::fs::symlink(home.join(".ssh"), work.join("keys")).unwrap();
    std::os::unix::fs::symlink(home.join(".ssh/id_rsa"), work.join("k")).unwrap();
    std::os::unix::fs::symlink(home.join("AnyBot"), work.join("a/up")).unwrap();
    let w = Value::from(work.to_str().unwrap());
    s.db.set_setting("bot.work_dir", Target::Bot(s.bot), w, "t")
        .await
        .unwrap();
    let gate =
        PermissionGate::new(s.db.clone(), home.clone()).with_timeout(Duration::from_millis(30));
    Tree {
        gate,
        s,
        home,
        work,
    }
}

impl Tree {
    async fn verdict(&self, tool: &str, args: Value) -> Verdict {
        let c = GateCall {
            bot_id: self.s.bot,
            thread_id: self.s.thread,
            turn_id: 1,
            step: 1,
            call_id: "c".into(),
            tool: tool.into(),
            category: None,
            args,
            stop: watch::channel(false).1,
        };
        self.gate.check(&c).await
    }

    async fn blocked(&self, tool: &str, args: Value) -> bool {
        match self.verdict(tool, args).await {
            Verdict::Deny(why) => why.contains("blocked"),
            Verdict::Allow(_) => false,
        }
    }

    async fn mode(&self, mode: &str) {
        let m = Value::from(mode);
        let t = Target::Bot(self.s.bot);
        self.s
            .db
            .set_setting("bot.permission_mode", t, m, "t")
            .await
            .unwrap();
    }
}

// FR-gate-10, NFR-gate-2, FR-files-20
#[tokio::test]
async fn links_dots_and_relative_paths_cannot_reach_ssh() {
    let t = tree("bypass-ssh").await;
    for path in [
        "keys/id_rsa",
        "k",
        "a/../keys/id_rsa",
        "../../.ssh/id_rsa",
        "a/../../../.ssh/id_rsa",
        "a/up/../.ssh/id_rsa",
        "./keys/../keys/id_rsa",
        "~/.ssh/id_rsa",
        "~/AnyBot/../.ssh/id_rsa",
    ] {
        assert!(
            t.blocked("read_file", json!({ "path": path })).await,
            "read {path}"
        );
        let edit = json!({ "path": path, "old_text": "", "new_text": "x" });
        assert!(t.blocked("edit_file", edit).await, "edit {path}");
    }
    let abs = format!("{}/.ssh/../.ssh/id_rsa", t.home.display());
    assert!(t.blocked("read_file", json!({ "path": abs })).await);
    for cmd in [
        "cat keys/id_rsa",
        "cat ./k",
        "cp ../../.ssh/id_rsa .",
        "cat a/up/../.ssh/id_rsa",
    ] {
        assert!(t.blocked("shell", json!({ "command": cmd })).await, "{cmd}");
    }
    // the work folder itself is not caught by any of this
    std::fs::write(t.work.join("a/ok.txt"), "ok").unwrap();
    t.mode("allow_all").await;
    assert!(!t.blocked("read_file", json!({ "path": "a/ok.txt" })).await);
}

// FR-gate-1, NFR-bot-3
#[tokio::test]
async fn anybot_s_own_folder_is_blocked_in_every_mode() {
    let t = tree("bypass-own").await;
    let own = anybot_tools::paths::data_dir(&t.s.db);
    let db = own.join("anybot.db");
    std::os::unix::fs::symlink(&own, t.work.join("data")).unwrap();
    for mode in ["allow_all", "rules", "ask_all"] {
        t.mode(mode).await;
        for path in [
            db.display().to_string(),
            "data/anybot.db".into(),
            "data/master.key".into(),
        ] {
            assert!(
                t.blocked("read_file", json!({ "path": path })).await,
                "{mode} {path}"
            );
            let edit = json!({ "path": path, "old_text": "", "new_text": "x" });
            assert!(t.blocked("edit_file", edit).await, "{mode} edit {path}");
        }
        for cmd in [
            format!("rm {}", db.display()),
            format!("echo x > {}", db.display()),
            "sqlite3 data/anybot.db .dump".to_owned(),
        ] {
            assert!(
                t.blocked("shell", json!({ "command": cmd })).await,
                "{mode} {cmd}"
            );
        }
    }
    let j = t
        .gate
        .try_input(
            t.s.bot,
            &TryInput {
                category: "file".into(),
                action: "write".into(),
                text: db.display().to_string(),
            },
        )
        .await
        .unwrap();
    assert_eq!((j.outcome, j.why.code()), (Outcome::Block, "own_data"));
    // 「allow all」 still lets the rest go at once
    t.mode("allow_all").await;
    let c = GateCall {
        bot_id: t.s.bot,
        thread_id: t.s.thread,
        turn_id: 1,
        step: 1,
        call_id: "c".into(),
        tool: "shell".into(),
        category: None,
        args: json!({ "command": format!("cat {}", db.display()) }),
        stop: watch::channel(false).1,
    };
    assert!(!t.gate.would_allow(&c).await);
    assert!(matches!(
        t.verdict("read_file", json!({ "path": "a/ok.txt" })).await,
        Verdict::Allow(_)
    ));
}

// NFR-gate-4
#[test]
fn rules_that_cannot_be_read_mean_ask_never_allow() {
    let (home, work, own) = (Path::new("/h"), Path::new("/h/w"), Path::new("/h/own"));
    let at = Where { home, work, own };
    let base = Base { home, work };
    let args = json!({ "command": "ls" });
    let c = Call {
        tool: "shell",
        category: None,
        args: &args,
    };
    for mode in [Mode::Rules, Mode::AskAll] {
        let j = judge_read(mode, None, &c, &at, &base);
        assert_eq!((j.outcome, j.why), (Outcome::Ask, Why::Error), "{mode:?}");
        // with the rules read, `ls` would go through in 「rules」
        let ok = judge_read(mode, Some(&[]), &c, &at, &base);
        assert_ne!(ok.why, Why::Error);
    }
    // 「allow all」 reads no rule; AnyBot's own folder is blocked even then
    let j = judge_read(Mode::AllowAll, None, &c, &at, &base);
    assert_eq!(j.outcome, Outcome::Allow);
    let rm = json!({ "command": "rm /h/own/anybot.db" });
    let c = Call {
        tool: "shell",
        category: None,
        args: &rm,
    };
    for mode in [Mode::Rules, Mode::AskAll, Mode::AllowAll] {
        let j = judge_read(mode, None, &c, &at, &base);
        assert_eq!(
            (j.outcome, j.why),
            (Outcome::Block, Why::OwnData),
            "{mode:?}"
        );
    }
}
