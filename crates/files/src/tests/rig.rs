//! A Bot with a work folder in a temp dir, and the tools to call.

use std::path::PathBuf;
use std::sync::Arc;

use anybot_store::{Db, FileSource, Vault};
use serde_json::Value;
use tokio::sync::watch;

use crate::{Files, Sandbox};
use anybot_tools::test_support::setup;
use anybot_tools::{Tool, ToolContext, ToolOutput};

pub struct Rig {
    pub db: Db,
    pub bot: i64,
    pub thread: i64,
    pub files: Files,
    pub vault: Vault,
    pub work: PathBuf,
    pub stop: watch::Sender<bool>,
    stop_rx: watch::Receiver<bool>,
}

pub async fn rig(name: &str) -> Rig {
    rig_with(name, None).await
}

pub async fn rig_with(name: &str, sandbox: Option<Arc<dyn Sandbox>>) -> Rig {
    let s = setup(&format!("files-{name}"), 0).await;
    let data = s.db.path().parent().unwrap().to_path_buf();
    let work = PathBuf::from(format!("{}-work", data.display()));
    anybot_store::scratch::track(&work);
    std::fs::create_dir_all(&work).unwrap();
    let work = work.canonicalize().unwrap();
    let target = anybot_store::Target::Bot(s.bot);
    s.db.set_setting(
        "bot.work_dir",
        target,
        work.to_str().unwrap().into(),
        "test",
    )
    .await
    .unwrap();
    let vault = Vault::new(Arc::new(FileSource::new(&data)));
    let mut files = Files::new(vault.clone())
        .with_permit_check(Arc::new(anybot_tools::test_support::AcceptAll));
    if let Some(sb) = sandbox {
        files = files.with_sandbox(sb);
    }
    let (stop, stop_rx) = watch::channel(false);
    Rig {
        db: s.db,
        bot: s.bot,
        thread: s.thread,
        files,
        vault,
        work,
        stop,
        stop_rx,
    }
}

impl Rig {
    pub fn ctx(&self) -> ToolContext {
        ToolContext {
            db: self.db.clone(),
            bot_id: self.bot,
            thread_id: self.thread,
            turn_id: 1,
            step: 1,
            call_id: "c1".into(),
            stop: self.stop_rx.clone(),
            permit: anybot_tools::Permit::unchecked(),
            sees: false,
            more: None,
        }
    }

    pub fn tool(&self, name: &str) -> Arc<dyn Tool> {
        self.files
            .tools()
            .into_iter()
            .find(|t| t.name() == name)
            .unwrap()
    }

    pub async fn call(&self, tool: &str, args: Value) -> ToolOutput {
        self.tool(tool).run(args, self.ctx()).await
    }

    pub fn path(&self, rel: &str) -> PathBuf {
        self.work.join(rel)
    }

    pub fn write(&self, rel: &str, text: &str) {
        let p = self.path(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    pub async fn set(&self, key: &str, value: Value) {
        let target = anybot_store::Target::System;
        self.db
            .set_setting(key, target, value, "test")
            .await
            .unwrap();
    }
}

/// Whether a process is still there (a zombie waiting for its parent is gone).
pub fn alive(pid: i32) -> bool {
    // `ps` knows the state on Linux and macOS alike: nothing at all, or Z, is gone
    std::process::Command::new("ps")
        .args(["-o", "stat=", "-p", &pid.to_string()])
        .output()
        .is_ok_and(|o| {
            let state = String::from_utf8_lossy(&o.stdout);
            !state.trim().is_empty() && !state.trim().starts_with(['Z', 'X'])
        })
}
