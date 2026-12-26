//! Judging a call without doing anything about it: no card, no log.

use super::PermissionGate;
use super::extract::Where;
use super::judge::{Call, judge_call};
use super::matcher::{Base, Outcome};

impl PermissionGate {
    /// Whether the rules let `call` run at once (neither asked nor blocked).
    pub(super) async fn allows_at_once(&self, call: &anybot_tools::GateCall) -> bool {
        self.dry_outcome(call).await == Some(Outcome::Allow)
    }

    /// Whether the rules block `call` outright (a Bot that asks is not blocked).
    pub(super) async fn blocks_outright(&self, call: &anybot_tools::GateCall) -> bool {
        self.dry_outcome(call).await == Some(Outcome::Block)
    }

    /// The code of why the rules block `call` outright, if they do.
    pub(super) async fn blocked_because(
        &self,
        call: &anybot_tools::GateCall,
    ) -> Option<&'static str> {
        let j = self.dry_judgement(call).await?;
        (j.outcome == Outcome::Block).then(|| j.why.code())
    }

    async fn dry_outcome(&self, call: &anybot_tools::GateCall) -> Option<Outcome> {
        self.dry_judgement(call).await.map(|j| j.outcome)
    }

    async fn dry_judgement(
        &self,
        call: &anybot_tools::GateCall,
    ) -> Option<super::judge::Judgement> {
        let s = self
            .setup(call.bot_id, super::project_thread(call))
            .await
            .ok()?;
        let (home, work) = (self.inner.home.as_path(), s.work.as_path());
        let own = self.inner.own.as_path();
        let c = Call {
            tool: &call.tool,
            category: call.category.as_deref(),
            args: &call.args,
        };
        let mut j = judge_call(
            s.mode,
            &s.rules,
            &c,
            &Where { home, work, own },
            &Base { home, work },
        );
        self.ask_if_unsandboxed(&mut j, &call.tool).await;
        self.box_it(&mut j, call, &s).await;
        Some(j)
    }
}

#[cfg(test)]
mod tests {
    use anybot_store::Target;
    use serde_json::json;
    use tokio::sync::watch;

    use super::PermissionGate;
    use anybot_tools::test_support::setup;
    use anybot_tools::{Gate, GateCall};

    fn call(bot: i64, thread: i64, tool: &str, args: serde_json::Value) -> GateCall {
        GateCall {
            bot_id: bot,
            thread_id: thread,
            turn_id: 1,
            step: 1,
            call_id: "c".into(),
            tool: tool.into(),
            category: None,
            args,
            stop: watch::channel(false).1,
        }
    }

    #[tokio::test]
    async fn would_allow_judges_without_asking_and_follows_the_mode() {
        let s = setup("gate-dry", 1).await;
        let g = PermissionGate::new(s.db.clone(), "/h/u".into());
        let shell = call(
            s.bot,
            s.thread,
            "shell",
            json!({ "command": "cat ~/.ssh/id_rsa" }),
        );
        let now = call(s.bot, s.thread, "now", json!({}));
        assert!(g.would_allow(&now).await, "the template allows `now`");
        // the Bot's own tools (#283): they only talk to the user or keep notes
        for own in [
            "work_notes",
            "ask_user",
            "activity_search",
            "react",
            "read_changes",
            "mark_change",
        ] {
            let c = call(s.bot, s.thread, own, json!({}));
            assert!(g.would_allow(&c).await, "the template allows {own}");
        }
        assert!(!g.would_allow(&shell).await, "a rule blocks it");
        let target = Target::Bot(s.bot);
        let all = json!("allow_all");
        s.db.set_setting("bot.permission_mode", target, all, "test")
            .await
            .unwrap();
        assert!(g.would_allow(&shell).await);
        assert!(
            s.db.read_since(0, 1000)
                .await
                .unwrap()
                .iter()
                .all(|e| { !e.data.kind.starts_with("gate.") })
        );
    }

    #[tokio::test]
    async fn block_why_names_why_a_call_is_blocked_without_asking() {
        let s = setup("gate-dry-why", 1).await;
        let g = PermissionGate::new(s.db.clone(), "/h/u".into());
        let shell = call(
            s.bot,
            s.thread,
            "shell",
            json!({ "command": "cat ~/.ssh/id_rsa" }),
        );
        assert_eq!(g.block_why(&shell).await, Some("rule"));
        let now = call(s.bot, s.thread, "now", json!({}));
        assert_eq!(g.block_why(&now).await, None);
        let own = anybot_tools::paths::data_dir(&s.db).join("anybot.db");
        let edit = call(
            s.bot,
            s.thread,
            "edit_file",
            json!({ "path": own.display().to_string() }),
        );
        assert_eq!(g.block_why(&edit).await, Some("own_data"));
    }

    // INV-acp-2
    #[tokio::test]
    async fn an_unasked_write_in_the_work_folder_follows_the_rules_not_the_place() {
        use anybot_store::NewGateRule;
        let s = setup("gate-dry-work", 1).await;
        let g = PermissionGate::new(s.db.clone(), "/h/u".into());
        let work =
            anybot_tools::paths::work_dir(&s.db, s.bot, None, std::path::Path::new("/h/u")).await;
        let write = |rel: &str| {
            call(
                s.bot,
                s.thread,
                "edit_file",
                json!({ "path": work.join(rel).display().to_string() }),
            )
        };
        assert!(
            g.would_allow(&write("x.md")).await,
            "the template allows the work folder"
        );
        s.db.gate_add_rule(
            s.bot,
            NewGateRule {
                category: "file".into(),
                action: "*".into(),
                target: "{workdir}/secret/**".into(),
                machine: "*".into(),
                result: "block".into(),
                note: "no secret".into(),
                enabled: true,
                hook: Default::default(),
            },
        )
        .await
        .unwrap();
        g.refresh(s.bot).await;
        assert!(
            !g.would_allow(&write("secret/k.txt")).await,
            "the person's rule applies"
        );
        assert!(g.would_allow(&write("x.md")).await);
    }

    // INV-risk-2
    #[tokio::test]
    async fn an_unasked_write_of_an_agents_command_settings_is_never_allowed() {
        let s = setup("gate-dry-settings", 1).await;
        let g = PermissionGate::new(s.db.clone(), "/h/u".into());
        let work =
            anybot_tools::paths::work_dir(&s.db, s.bot, None, std::path::Path::new("/h/u")).await;
        for rel in [".claude/settings.json", ".mcp.json", ".codex/config.toml"] {
            let c = call(
                s.bot,
                s.thread,
                "edit_file",
                json!({ "path": work.join(rel).display().to_string() }),
            );
            assert!(!g.would_allow(&c).await, "{rel}");
            assert_eq!(g.block_why(&c).await, Some("own_data"), "{rel}");
        }
    }
}
