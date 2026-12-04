//! The other two moments rules run at: the user's message arrives (it is read before the Bot
//! sees it) and a tool finished (its result is read before the Bot sees it).

use anybot_core::coded;
use anybot_provider::{Part, Role};
use serde_json::json;

use super::label;
use crate::error::Result;
use crate::turn::Turn;

impl Turn<'_> {
    /// Run the rules of the moment 「message」 over what the user said: a fix changes the words
    /// the Bot reads this turn (not the chat), a flag only marks. Written down once a turn.
    pub(in crate::turn) async fn read_message_rules(&mut self) -> Result<()> {
        let user = self.replies.user.clone();
        if user.is_empty() || !self.replies.rules.iter().any(|r| r.phase == "message") {
            return Ok(());
        }
        let got = self.replies.run("message", &user);
        if got.text != user {
            let mut hit = false;
            for m in self
                .messages
                .iter_mut()
                .rev()
                .filter(|m| m.role == Role::User)
            {
                for p in &mut m.content {
                    if let Part::Text(t) = p
                        && t.contains(&user)
                    {
                        *t = t.replace(&user, &got.text);
                        hit = true;
                    }
                }
                if hit {
                    break;
                }
            }
        }
        if self.replies.message_done {
            return Ok(());
        }
        self.replies.message_done = true;
        self.log_hits(&got, "message", false).await?;
        for id in got.flags.iter().chain(got.retry.iter()) {
            self.flag_note(*id).await?;
        }
        Ok(())
    }

    /// Run the rules of the moment 「after」 over a tool's result.
    pub(in crate::turn) async fn read_result_rules(&self, text: String) -> Result<String> {
        if !self.replies.rules.iter().any(|r| r.phase == "after") {
            return Ok(text);
        }
        let got = self.replies.run("after", &text);
        self.log_hits(&got, "after", true).await?;
        for id in &got.flags {
            self.flag_note(*id).await?;
        }
        Ok(got.text)
    }

    async fn log_hits(&self, got: &anybot_core::Applied, phase: &str, in_step: bool) -> Result<()> {
        for h in &got.hits {
            let mut body = json!({ "rule": h.rule, "phase": phase, "how": h.how });
            if let Some((from, to)) = &h.change {
                body["from"] = json!(from);
                body["to"] = json!(to);
            }
            if in_step {
                self.emit_step("rule.hit", body).await?;
            } else {
                self.emit("rule.hit", body).await?;
            }
        }
        let ids = got.hits.iter().map(|h| h.rule).collect();
        self.agent.db().gate_note_hits(ids).await?;
        self.rule_errors(got, phase).await
    }

    async fn flag_note(&self, rule: i64) -> Result<()> {
        if let Some(r) = self.replies.rules.iter().find(|r| r.id == rule) {
            let note = coded("rule_flag", &[("rule", &label(r))]);
            self.emit("turn.note", json!({ "text": note })).await?;
        }
        Ok(())
    }
}
