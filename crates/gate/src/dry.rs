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

    async fn dry_outcome(&self, call: &anybot_tools::GateCall) -> Option<Outcome> {
        let s = self.setup(call.bot_id).await.ok()?;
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
        Some(j.outcome)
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
        for own in ["work_notes", "ask_user", "activity_search", "react"] {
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
}
