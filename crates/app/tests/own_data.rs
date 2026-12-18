//! AnyBot's own data folder stays closed in 「allow all」 (NFR-bot-3): the
//! gate blocks what it can see, and the sandbox (this very binary as the
//! Landlock launcher) stops the command that hides the path from the gate.

#[cfg(test)]
mod real {
    use std::path::{Path, PathBuf};
    use std::sync::Arc;

    use anybot_files::Files;
    use anybot_gate::PermissionGate;
    use anybot_sandbox::{Engine, Jail};
    use anybot_store::{FileSource, Target, Vault};
    use anybot_tools::test_support::setup;
    use anybot_tools::{Gate, GateCall, Tool, ToolContext, Verdict};
    use serde_json::{Value, json};

    struct Rig {
        s: anybot_tools::test_support::Setup,
        gate: PermissionGate,
        shell: Arc<dyn Tool>,
        data: PathBuf,
    }

    async fn rig(engine: Engine) -> Rig {
        let s = setup("own-data", 0).await;
        let data = anybot_tools::paths::data_dir(&s.db);
        let work = PathBuf::from(format!("{}-work", data.display()));
        anybot_store::scratch::track(&work);
        std::fs::create_dir_all(&work).unwrap();
        for (k, v) in [
            ("bot.work_dir", Value::from(work.to_str().unwrap())),
            ("bot.permission_mode", "allow_all".into()),
            ("bot.tools.files", true.into()),
        ] {
            s.db.set_setting(k, Target::Bot(s.bot), v, "test")
                .await
                .unwrap();
        }
        let home = work.clone();
        let gate = PermissionGate::new(s.db.clone(), home.clone()).with_sandbox_support(true);
        let jail = Arc::new(Jail::new(engine, Arc::new(gate.clone()), home));
        let vault = Vault::new(Arc::new(FileSource::new(&data)));
        let files = Files::new(vault)
            .with_sandbox(jail)
            .with_permit_check(gate.permit_check());
        let shell = files
            .tools()
            .into_iter()
            .find(|t| t.name() == "shell")
            .unwrap();
        Rig {
            s,
            gate,
            shell,
            data,
        }
    }

    impl Rig {
        /// Ask the gate, then run the shell with its permit; `None` when the gate said no.
        async fn shell(&self, id: &str, command: &str) -> Option<String> {
            let args = json!({ "command": command });
            let call = GateCall {
                bot_id: self.s.bot,
                thread_id: self.s.thread,
                turn_id: 1,
                step: 1,
                call_id: id.into(),
                tool: "shell".into(),
                category: Some("files".into()),
                args: args.clone(),
                stop: tokio::sync::watch::channel(false).1,
            };
            let Verdict::Allow(permit) = self.gate.check(&call).await else {
                return None;
            };
            let ctx = ToolContext {
                db: self.s.db.clone(),
                bot_id: self.s.bot,
                thread_id: self.s.thread,
                turn_id: 1,
                step: 1,
                call_id: id.into(),
                stop: tokio::sync::watch::channel(false).1,
                permit,
                sees: false,
                more: None,
            };
            Some(self.shell.run(args, ctx).await.text)
        }
    }

    fn size(p: &Path) -> u64 {
        std::fs::metadata(p).map(|m| m.len()).unwrap_or(0)
    }

    // FR-prov-10, NFR-bot-3
    #[tokio::test]
    async fn in_allow_all_a_command_cannot_change_anybot_db() {
        let engine = Engine::detect(env!("CARGO_BIN_EXE_anybot").into());
        if !engine.available() {
            eprintln!("SKIPPED: this kernel has no Landlock");
            return;
        }
        let r = rig(engine).await;
        let db = r.data.join("anybot.db");
        let before = size(&db);
        assert!(before > 0);
        // the gate sees the path and blocks it, in 「allow all」 too
        let seen = format!("echo x >> {}", db.display());
        assert_eq!(r.shell("c1", &seen).await, None);
        let rm = format!("rm -f {}", db.display());
        assert_eq!(r.shell("c2", &rm).await, None);
        // a path the gate cannot read is allowed, and the sandbox stops it
        let (parent, name) = (r.data.parent().unwrap(), r.data.file_name().unwrap());
        let hidden = format!(
            "D={}; N={}; echo x >> \"$D/$N/anybot.db\"; rm -f \"$D/$N/anybot.db\"; cat \"$D/$N/anybot.db\" | head -c 4",
            parent.display(),
            name.to_string_lossy()
        );
        let out = r
            .shell("c3", &hidden)
            .await
            .expect("allow all lets it start");
        assert!(
            out.contains("ermission denied") || out.contains("not permitted"),
            "{out}"
        );
        assert!(!out.contains("SQLite"), "{out}");
        assert_eq!(size(&db), before);
        // the rest of the machine is open: the work folder can be written
        let ok = r
            .shell("c4", "echo fine > ok.txt && cat ok.txt")
            .await
            .unwrap();
        assert!(ok.contains("fine"), "{ok}");
    }

    // FR-skill-16, NFR-bot-3
    #[tokio::test]
    async fn a_skills_script_in_the_cache_runs_in_the_sandbox_and_the_rest_stays_closed() {
        let engine = Engine::detect(env!("CARGO_BIN_EXE_anybot").into());
        if !engine.available() {
            eprintln!("SKIPPED: this kernel has no Landlock");
            return;
        }
        let r = rig(engine).await;
        let scripts = r.data.join("skills-cache/7/scripts");
        std::fs::create_dir_all(&scripts).unwrap();
        std::fs::write(scripts.join("a.sh"), "echo skill-ran\n").unwrap();
        let run = format!("sh {}", scripts.join("a.sh").display());
        let out = r.shell("s1", &run).await.expect("the gate lets it run");
        assert!(out.contains("skill-ran"), "{out}");
        // the database next to it stays unreadable, and the cache cannot be written
        let (parent, name) = (r.data.parent().unwrap(), r.data.file_name().unwrap());
        let hidden = format!(
            "D={}; N={}; head -c 6 \"$D/$N/anybot.db\"; echo x >> \"$D/$N/skills-cache/7/scripts/a.sh\"",
            parent.display(),
            name.to_string_lossy()
        );
        let out = r
            .shell("s2", &hidden)
            .await
            .expect("allow all lets it start");
        assert!(!out.contains("SQLite"), "{out}");
        assert_eq!(
            std::fs::read_to_string(scripts.join("a.sh")).unwrap(),
            "echo skill-ran\n"
        );
    }
}
