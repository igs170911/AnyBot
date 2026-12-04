//! The rules that run when the answer is about to be sent (09-2, FR-rule-2): they are read when
//! the turn starts, and what they change is what is shown and kept.

use anybot_core::{Ctx, TextRule, apply};
use anybot_store::{Db, engine_rule};
use serde_json::json;

use super::Turn;
use crate::error::Result;

/// The rules about text in force for the Bot answering, and the user's message they read.
#[derive(Debug, Default)]
pub(super) struct Replies {
    rules: Vec<TextRule>,
    user: String,
}

impl Replies {
    /// The rules of `bot`, and the latest message of the user in `thread`.
    pub(super) async fn load(db: &Db, bot: i64, thread: i64) -> Result<Self> {
        let rules = db
            .gate_text_rules(bot)
            .await?
            .iter()
            .map(engine_rule)
            .collect();
        let user = db
            .thread_history(thread)
            .await?
            .iter()
            .rev()
            .find(|e| e.data.kind == "chat.user")
            .and_then(|e| serde_json::from_str::<serde_json::Value>(&e.data.body).ok())
            .and_then(|b| b.get("text").and_then(|t| t.as_str().map(str::to_owned)))
            .unwrap_or_default();
        Ok(Self { rules, user })
    }

    fn ctx(&self) -> Ctx<'_> {
        Ctx {
            user: &self.user,
            unverified: false,
        }
    }
}

impl Turn<'_> {
    /// Run the reply rules over the whole answer: what they change is the text that is kept, and
    /// each rule that matched is counted and written into the activity log (FR-rule-14).
    pub(super) async fn settle(&mut self) -> Result<()> {
        if self.replies.rules.is_empty() || self.text.is_empty() {
            return Ok(());
        }
        let got = apply(
            &self.replies.rules,
            "reply",
            &self.text,
            &self.replies.ctx(),
        );
        for h in &got.hits {
            let mut body = json!({ "rule": h.rule, "phase": "reply", "how": h.how });
            if let Some((from, to)) = &h.change {
                body["from"] = json!(from);
                body["to"] = json!(to);
            }
            self.emit("rule.hit", body).await?;
        }
        let ids: Vec<i64> = got.hits.iter().map(|h| h.rule).collect();
        self.agent.db().gate_note_hits(ids).await?;
        self.text = got.text;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_read_before_rules_are_loaded() {
        let r = Replies::default();
        assert!(r.rules.is_empty());
        assert_eq!(r.ctx().user, "");
    }
}
